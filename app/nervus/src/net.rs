//! One round of tests with the Windows network functions. The only place with `unsafe` code.

use nervus_core::{Link, LinkKind, Method, Round};
use std::ffi::c_void;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::NetworkManagement::IpHelper::*;
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::NetworkManagement::WiFi::*;
use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime;

const CLOUDFLARE: Ipv4Addr = Ipv4Addr::new(1, 1, 1, 1);
const GOOGLE: Ipv4Addr = Ipv4Addr::new(8, 8, 8, 8);
/// Adapters of VPNs and virtual machines say nothing about the real line.
const VIRTUAL: [&str; 6] = ["virtual", "tailscale", "hyper-v", "vpn", "tap-windows", "wi-fi direct"];

/// Seconds the PC was awake, standby excluded.
pub fn awake() -> f64 {
    let mut ticks = 0u64;
    unsafe { QueryUnbiasedInterruptTime(&mut ticks) };
    ticks as f64 / 1e7
}

/// Seconds since the PC started, standby included.
pub fn uptime() -> f64 {
    unsafe { GetTickCount64() as f64 / 1000.0 }
}

/// The language Windows itself is shown in.
pub fn windows_is_german() -> bool {
    // The low ten bits are the language, 7 is German.
    unsafe { GetUserDefaultUILanguage() & 0x3FF == 7 }
}

/// Addresses are passed to Windows in network byte order.
fn raw(ip: Ipv4Addr) -> u32 {
    u32::from_ne_bytes(ip.octets())
}

/// The adapter in use and the address of its router.
fn route() -> (Link, Option<Ipv4Addr>) {
    let mut best = 0u32;
    unsafe { GetBestInterface(raw(CLOUDFLARE), &mut best) };
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size = 32_768u32;
    // u64 keeps the structures in the buffer aligned.
    let mut buffer: Vec<u64> = Vec::new();
    for _ in 0..3 {
        buffer.resize(size as usize / 8 + 1, 0);
        let code = unsafe { GetAdaptersAddresses(u32::from(AF_INET), flags, null(), buffer.as_mut_ptr().cast(), &mut size) };
        match code {
            0 => break,
            ERROR_BUFFER_OVERFLOW => continue,
            _ => return Default::default(),
        }
    }
    let mut choices = Vec::new();
    let mut next = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
    while let Some(a) = unsafe { next.as_ref() } {
        next = a.Next;
        let kind = match a.IfType {
            IF_TYPE_ETHERNET_CSMACD => LinkKind::Lan,
            IF_TYPE_IEEE80211 => LinkKind::Wifi,
            _ => continue,
        };
        if a.OperStatus != IfOperStatusUp {
            continue;
        }
        let adapter = unsafe { wide(a.Description) };
        let lower = adapter.to_lowercase();
        if VIRTUAL.iter().any(|v| lower.contains(v)) {
            continue;
        }
        let router = unsafe { a.FirstGatewayAddress.as_ref() }.and_then(|g| {
            let address = unsafe { g.Address.lpSockaddr.cast::<SOCKADDR_IN>().as_ref() }?;
            (address.sin_family == AF_INET).then(|| Ipv4Addr::from(unsafe { address.sin_addr.S_un.S_addr }.to_ne_bytes()))
        });
        let index = unsafe { a.Anonymous1.Anonymous.IfIndex };
        let mut row = MIB_IF_ROW2 { InterfaceIndex: index, ..Default::default() };
        let counted = unsafe { GetIfEntry2(&mut row) } == 0;
        let link = Link {
            kind,
            adapter,
            mbit: (a.ReceiveLinkSpeed as f64 / 1e6).round() as u32,
            received: if counted { row.InOctets } else { 0 },
            sent: if counted { row.OutOctets } else { 0 },
        };
        choices.push(((index == best, router.is_some(), kind == LinkKind::Wifi), link, router));
    }
    choices.into_iter().max_by_key(|c| c.0).map(|(_, link, router)| (link, router)).unwrap_or_default()
}

unsafe fn wide(text: *const u16) -> String {
    if text.is_null() {
        return String::new();
    }
    let mut n = 0;
    while unsafe { *text.add(n) } != 0 {
        n += 1;
    }
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, n) })
}

/// A single ping to the internet.
pub fn ping_once() -> Option<u32> {
    ping(CLOUDFLARE)
}

fn ping(ip: Ipv4Addr) -> Option<u32> {
    let icmp: HANDLE = unsafe { IcmpCreateFile() };
    if icmp.is_null() || icmp == INVALID_HANDLE_VALUE {
        return None;
    }
    let mut reply = [0u64; 32];
    let count = unsafe {
        IcmpSendEcho(icmp, raw(ip), c"NW".as_ptr().cast(), 2, null(), reply.as_mut_ptr().cast(), size_of_val(&reply) as u32, 1100)
    };
    unsafe { IcmpCloseHandle(icmp) };
    let echo = unsafe { &*reply.as_ptr().cast::<ICMP_ECHO_REPLY>() };
    (count > 0 && echo.Status == 0).then_some(echo.RoundTripTime)
}

/// Time to open a connection to port 443, for networks that filter pings.
fn connect(ip: Ipv4Addr) -> Option<u32> {
    let start = Instant::now();
    TcpStream::connect_timeout(&SocketAddr::from((ip, 443)), Duration::from_millis(1250)).ok()?;
    Some((start.elapsed().as_secs_f64() * 1000.0).round().max(1.0) as u32)
}

/// Signal quality in percent. Network names are never read out.
fn wifi_signal() -> Option<u32> {
    let mut client: HANDLE = null_mut();
    let mut version = 0u32;
    if unsafe { WlanOpenHandle(2, null(), &mut version, &mut client) } != 0 {
        return None;
    }
    let mut list: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
    let mut signal = None;
    if unsafe { WlanEnumInterfaces(client, null(), &mut list) } == 0 && !list.is_null() {
        let items = unsafe { std::slice::from_raw_parts((*list).InterfaceInfo.as_ptr(), (*list).dwNumberOfItems as usize) };
        for item in items.iter().filter(|i| i.isState == wlan_interface_state_connected) {
            let mut size = 0u32;
            let mut data: *mut c_void = null_mut();
            let code = unsafe {
                WlanQueryInterface(client, &item.InterfaceGuid, wlan_intf_opcode_current_connection, null(), &mut size, &mut data, null_mut())
            };
            if code == 0 && !data.is_null() {
                let state = unsafe { &*data.cast::<WLAN_CONNECTION_ATTRIBUTES>() };
                signal = Some(state.wlanAssociationAttributes.wlanSignalQuality);
                unsafe { WlanFreeMemory(data) };
                break;
            }
        }
        unsafe { WlanFreeMemory(list.cast()) };
    }
    unsafe { WlanCloseHandle(client, null()) };
    signal
}

/// Remembers between rounds whether pings are worth trying.
#[derive(Default)]
pub struct Tester {
    retry_icmp: f64,
    icmp_failed: u32,
}

impl Tester {
    pub fn round(&mut self, latency_limit: u32) -> Round {
        let (link, router_ip) = route();
        if link.kind == LinkKind::Offline {
            return Round { link, ..Round::default() };
        }
        let wifi_signal = if link.kind == LinkKind::Wifi { wifi_signal() } else { None };
        let try_icmp = awake() >= self.retry_icmp;
        std::thread::scope(|s| {
            let router = s.spawn(move || router_ip.and_then(ping));
            let mut pings = None;
            let mut early = None;
            if try_icmp {
                let a = s.spawn(|| ping(CLOUDFLARE));
                let b = s.spawn(|| ping(GOOGLE));
                // Start an independent test while waiting for ping timeouts.
                let started = Instant::now();
                while !(a.is_finished() || b.is_finished()) && started.elapsed() < Duration::from_millis(180) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                if !(a.is_finished() || b.is_finished()) {
                    early = connect(CLOUDFLARE);
                }
                let pair = [a.join().unwrap_or(None), b.join().unwrap_or(None)];
                if pair.iter().any(Option::is_some) {
                    *self = Self::default();
                    let router = router.join().unwrap_or(None);
                    return Round { link, router, targets: pair, wifi_signal, method: Method::Ping, pings: Some(pair) };
                }
                // One lost pair is packet loss. Two in a row look like filtered ICMP.
                self.icmp_failed += 1;
                if self.icmp_failed >= 2 {
                    self.retry_icmp = awake() + if self.icmp_failed == 2 { 10.0 } else { 60.0 };
                }
                pings = Some(pair);
            }
            let first = early.or_else(|| connect(CLOUDFLARE));
            let second = if first.is_none_or(|ms| ms > latency_limit.max(25)) { connect(GOOGLE) } else { None };
            let router = router.join().unwrap_or(None);
            Round { link, router, targets: [first, second], wifi_signal, method: Method::Tcp, pings }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs a network, so it only checks that a round finishes and fits together.
    #[test]
    fn a_real_round_is_consistent() {
        let round = Tester::default().round(90);
        println!("{round:?}");
        if round.link.kind == LinkKind::Offline {
            assert!(round.latency().is_none());
        } else {
            assert!(!round.link.adapter.is_empty() && round.link.mbit > 0);
        }
        assert!(uptime() >= awake() - 1.0);
    }
}
