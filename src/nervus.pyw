# Nervus • connection monitor by Synapse Labs
import ctypes as C, ctypes.wintypes as W, os, sys, json, time, threading, traceback, math
from collections import Counter, deque
from struct import unpack_from as read
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
P=C.c_void_p; I=C.c_int; D=W.DWORD; L=C.c_ssize_t; U=C.c_size_t; S=C.c_wchar_p
ref=C.byref; buf=C.create_string_buffer
u=C.windll.user32; g=C.windll.gdi32; k=C.windll.kernel32; sh=C.windll.shell32; ip=C.windll.iphlpapi
def api(lib,name,r,*args):
 f=getattr(lib,name);f.restype=r;f.argtypes=args;return f
for lib,types in [(k,'GetModuleHandleW OpenProcess CreateMutexW'),(u,'CreateWindowExW LoadCursorW LoadImageW GetDC GetForegroundWindow GetFocus SetFocus CreatePopupMenu FindWindowW BeginPaint GetParent'),(g,'CreateCompatibleDC CreateCompatibleBitmap CreateSolidBrush CreatePen CreateFontW SelectObject GetStockObject'),(ip,'IcmpCreateFile')]:
 for fn in types.split():getattr(lib,fn).restype=P
for name in 'DefWindowProcW SendMessageW'.split():api(u,name,L,P,I,U,L)
api(k,'QueryFullProcessImageNameW',I,P,D,S,P)
api(ip,'IcmpSendEcho',D,P,D,P,W.WORD,P,P,D,D)
api(ip,'IcmpCloseHandle',I,P)
api(u,'GetRawInputData',D,P,D,P,P,D)
api(g,'CreateFontW',P,*([I]*13),S)
api(u,'CreateWindowExW',P,D,S,S,D,I,I,I,I,P,P,P,P)
api(u,'DrawTextW',I,P,S,I,P,D)
api(u,'SetWindowTextW',I,P,S)
api(u,'GetWindowTextW',I,P,S,I)
api(u,'AppendMenuW',I,P,I,U,S)
api(sh,'Shell_NotifyIconW',I,D,P)
api(u,'WindowFromPoint',P,W.POINT)
u.GetShellWindow.restype=P
root=Path(__file__).resolve().parent
sys.path.insert(0,str(root))
import games,lang,licensing,discord
brand=json.loads((root/'brand.json').read_text(encoding='utf-8-sig'))
NAME=brand['name'];APPID=brand['id']
test='--test' in sys.argv
home=Path(os.getenv('NERVUS_HOME') or Path(os.environ['LOCALAPPDATA'])/NAME)
data=home/('test' if test else 'data');data.mkdir(parents=True,exist_ok=True)
os.chdir(home)
statsfile=data/'totals.json' if test else home/'totals.json'
cfg=data/'settings.json' if test else home/'settings.json'
licfile=data/'license.txt' if test else home/'license.txt'
# Store packages have an identity. Windows then handles updates, autostart and notifications.
_n=D(0);packaged=k.GetCurrentPackageFullName(ref(_n),None)==122
if not packaged:sh.SetCurrentProcessExplicitAppUserModelID(S(APPID))
k.GetUserDefaultUILanguage.restype=W.WORD
system_german=k.GetUserDefaultUILanguage()&1023==7
german=False
def T(s):return s if german else lang.english(s)
def dec(s):return s.replace('.',',') if german else s
def log():
 with open('errors.txt','a',encoding='utf8') as f:traceback.print_exc(file=f)
# Windows notifications run in a short-lived process so the collector does not retain WinRT.
def toast_send(title,body):
 import uuid
 from html import escape
 rt=C.windll.combase
 def ok(hr):
  if hr<0:raise OSError(hex(hr & 0xffffffff))
 def string(s):
  x=P();ok(rt.WindowsCreateString(s,len(s.encode('utf-16-le'))//2,ref(x)));return x
 def guid(s):return buf(uuid.UUID(s).bytes_le)
 def factory(name,iid):
  x=P();ok(rt.RoGetActivationFactory(string(name),guid(iid),ref(x)));return x
 def call(obj,n,*args):
  ptr=C.cast(obj,C.POINTER(C.POINTER(P)))[0][n]
  ok(C.WINFUNCTYPE(I,*([P]*(len(args)+1)))(ptr)(obj,*args))
 ok(rt.RoInitialize(1))
 manager=factory('Windows.UI.Notifications.ToastNotificationManager','50ac103f-d235-4598-bbef-98fe4d1a3ad4')
 notifier=P();call(manager,6,ref(notifier)) if packaged else call(manager,7,string(APPID),ref(notifier))
 state=I()
 try:call(notifier,8,ref(state))
 except OSError as exc:
  if '80070490' not in str(exc):raise
 if state.value:return 10+state.value
 doc=P();ok(rt.RoActivateInstance(string('Windows.Data.Xml.Dom.XmlDocument'),ref(doc)))
 io=P();call(doc,0,guid('6cd0e74e-ee65-4489-9ebf-ca43e87ba637'),ref(io))
 xml='<toast><visual><binding template="ToastGeneric"><text>'+escape(title)+'</text><text>'+escape(body)+'</text></binding></visual></toast>'
 call(io,6,string(xml))
 xmldoc=P();call(doc,0,guid('f7f3a506-1e87-42d6-bcfb-b8c809fa5494'),ref(xmldoc))
 make=factory('Windows.UI.Notifications.ToastNotification','04124b20-82c6-4229-b109-fd9ed4662b53')
 toast=P();call(make,6,xmldoc,ref(toast));call(notifier,6,toast)
 return 0
if '--toast' in sys.argv:
 try:sys.exit(toast_send(sys.argv[-2],sys.argv[-1]))
 except Exception:log();sys.exit(1)

def crash(kind,exc,tb):
 with open('errors.txt','a',encoding='utf8') as f:traceback.print_exception(kind,exc,tb,file=f)
 if sys.stderr:traceback.print_exception(kind,exc,tb)
 else:u.MessageBoxW(None,T(NAME+' konnte nicht starten. Details stehen in errors.txt im Datenordner.'),NAME,0x10)
sys.excepthook=crash
repaired=[]
def load(p,default):
 # Fall back to the previous save, then to defaults. Damaged files are kept for inspection.
 for path in (p,p.with_suffix('.bak')):
  if not path.exists():continue
  try:
   obj=json.loads(path.read_text(encoding='utf-8-sig'))
   if not isinstance(obj,dict):raise ValueError('JSON object expected')
   if path!=p:repaired.append(p.stem+' aus der letzten Sicherung geladen')
   return obj
  except ValueError:
   log();path.replace(path.with_name(path.name+'.defekt'))
   if path!=p or not p.with_suffix('.bak').exists():repaired.append(p.stem+' war beschädigt und wurde neu angelegt')
 return default
def save(p,obj):
 tmp=p.with_suffix('.tmp')
 with tmp.open('w',encoding='utf8') as f:
  f.write(json.dumps(obj,ensure_ascii=False,sort_keys=True));f.flush();os.fsync(f.fileno())
 if p.exists():p.replace(p.with_suffix('.bak'))
 tmp.replace(p)
def stamp():return time.strftime('%Y-%m-%d %H:%M:%S')
def awake():
 t=C.c_ulonglong();k.QueryUnbiasedInterruptTime(ref(t));return t.value/1e7
def uptime():
 k.GetTickCount64.restype=U
 return k.GetTickCount64()/1000
def duration(n):
 n=int(n);return f'{n//3600:,} h  {n//60%60:02} min'.replace(',','.' if german else ',') if n>=3600 else f'{n//60} min  {n%60:02} s'
def num(n):return f'{int(n):,}'.replace(',','.' if german else ',')
def ms(n):return '–' if n<0 else str(n)+' ms'
def rate(n):return dec('%g'%(n/1000))+' Gbit/s' if n>=1000 else str(n)+' Mbit/s'
front_path=''
def foreground():
 global front_path
 front_path=''
 win=u.GetForegroundWindow()
 if not win:return ''
 pid=D();u.GetWindowThreadProcessId(P(win),ref(pid))
 if not pid.value:return ''
 proc=k.OpenProcess(0x1000,0,pid)
 if not proc:return ''
 try:
  name=C.create_unicode_buffer(1024);n=D(1024)
  if not k.QueryFullProcessImageNameW(P(proc),0,name,ref(n)):return ''
  key=os.path.basename(name.value)[:-4]
  if pid.value==os.getpid():return NAME
  if key.lower() in ('lockapp','logonui','dwm','searchhost','startmenuexperiencehost','shellexperiencehost'):return ''
  if key=='explorer' and win==u.GetShellWindow():return ''
  front_path=name.value
  return key
 finally:k.CloseHandle(P(proc))
def route():
 idx=D();ip.GetBestInterface(0x01010101,ref(idx))
 n=D(32768);a=buf(n.value)
 flags=0x80|2|4|8
 r=ip.GetAdaptersAddresses(2,flags,None,a,ref(n))
 if r==111:
  a=buf(n.value);r=ip.GetAdaptersAddresses(2,flags,None,a,ref(n))
 if r:return ('Offline','',0,None,0,0)
 ptr=C.addressof(a);choices=[]
 while ptr:
  raw=C.string_at(ptr,232)
  ptr=read('Q',raw,8)[0];ix=read('I',raw,4)[0]
  typ,status=read('II',raw,100)
  if typ not in (6,71) or status!=1:continue
  desc=C.wstring_at(read('Q',raw,64)[0])
  if any(t in desc.lower() for t in ('virtual','tailscale','hyper-v','vpn','tap-windows','wi-fi direct')):continue
  tx,rx,_,gp=read('QQQQ',raw,184)
  gw=None
  if gp:
   addr=P.from_address(gp+16).value
   if addr:gw=read('I',C.string_at(addr,8),4)[0]
  row=buf(4096);D.from_buffer(row,8).value=ix
  inc,out=0,0
  if ip.GetIfEntry2(row)==0:
   inc=read('Q',row,1208)[0];out=read('Q',row,1280)[0]
  choices.append((ix==idx.value,gw is not None,typ,desc,round(rx/1e6),gw,inc,out))
 if not choices:return ('Offline','',0,None,0,0)
 _,_,typ,desc,speed,gw,inc,out=max(choices)
 return ('WLAN' if typ==71 else 'LAN',desc,speed,gw,inc,out)
def ping(addr):
 if not addr:return -1
 h=ip.IcmpCreateFile()
 if not h or h==P(-1).value:return -1
 try:
  response=buf(128)
  if ip.IcmpSendEcho(h,addr,b'NW',2,None,response,128,1100) and not read('I',response,4)[0]:return read('I',response,8)[0]
  return -1
 finally:ip.IcmpCloseHandle(h)
def wifi_quality():
 # Connection quality, no network names or location history
 try:
  wl=C.windll.wlanapi;h=P();ver=D();lst=P()
  if wl.WlanOpenHandle(2,None,ref(ver),ref(h)):return -1
  try:
   if not wl.WlanEnumInterfaces(h,None,ref(lst)):
    try:
     for i in range(D.from_address(lst.value).value):
      item=lst.value+8+i*532
      if D.from_address(item+528).value!=1:continue
      size=D();p=P()
      if wl.WlanQueryInterface(h,P(item),7,None,ref(size),ref(p),None)==0:
       try:return D.from_address(p.value+576).value
       finally:wl.WlanFreeMemory(p)
    finally:wl.WlanFreeMemory(lst)
  finally:wl.WlanCloseHandle(h,None)
 except Exception:pass
 return -1
# ICMP can be filtered even while ordinary applications work.
retry_icmp=0.;icmp_failed=0
def connect_ms(ipaddr):
 import socket
 try:
  with socket.socket(socket.AF_INET,socket.SOCK_STREAM) as conn:
   conn.settimeout(1.25)
   t=time.perf_counter()
   conn.connect((ipaddr,443))
   return max(1,round((time.perf_counter()-t)*1000))
 except OSError:return -1
def measure():
 # Last item: the raw ping pair of this round, or None while ICMP is suspended.
 global retry_icmp,icmp_failed
 link=route()
 if link[0]=='Offline':return link,[-1,-1,-1],-1,'Link',None
 router_test=pool.submit(ping,link[3])
 quality=wifi_quality() if link[0]=='WLAN' else -1
 check=awake()>=retry_icmp
 if check:
  a=pool.submit(ping,0x01010101);b=pool.submit(ping,0x08080808)
  try:a.result(timeout=.18)
  except TimeoutError:pass
  if not (a.done() and a.result()>=0 or b.done() and b.result()>=0):
   # Start an independent test while waiting for ICMP timeouts.
   one=connect_ms('1.1.1.1')
  else:one=None
  c,g1=a.result(),b.result()
  if max(c,g1)>=0:
   retry_icmp=0.;icmp_failed=0
   return link,[router_test.result(),c,g1],quality,'Ping',(c,g1)
  # One lost pair is packet loss. Two in a row look like filtered ICMP.
  icmp_failed+=1
  if icmp_failed>=2:retry_icmp=awake()+(10 if icmp_failed==2 else 60)
  pair=(c,g1)
 else:one=connect_ms('1.1.1.1');pair=None
 other=connect_ms('8.8.8.8') if one is None or one<0 or one>max(25,settings['limits'][1]) else -1
 return link,[router_test.result(),one if one is not None else -1,other],quality,'TCP',pair
if '--probe' in sys.argv:
 pool=ThreadPoolExecutor(4)
 print(measure(),awake(),uptime());sys.exit()

name=APPID+('.Test' if test else '')
mutex=k.CreateMutexW(None,False,'Local\\'+name)
if k.GetLastError()==183:
 old=u.FindWindowW(name,None)
 if old:u.PostMessageW(P(old),0x8101,0,0)
 sys.exit()
settings={'alerts':True,'limits':[0,90,5,6],'keys':False,'mouse':False,'apps':False,'games':False,'wifi':25,'studio':True,'lang':'en','ready':False,'discord':False,'rich_timer':True,'rich_button':True}
settings.update(load(cfg,{}))
if test:brand['discord_id']='1';settings.update(discord=True,keys=True,mouse=True,apps=True,games=True,ready=True,lang='en' if '--english' in sys.argv else 'de')
def set_language():
 global german
 german=settings['lang']=='de' or settings['lang']!='en' and system_german
set_language()
licence=None
def load_licence():
 global licence
 try:licence=licensing.check(licfile.read_text(encoding='utf8'),brand['public_key'])
 except (OSError,ValueError):licence=None
load_licence()
pro=licensing.active(licence)
from datetime import date,timedelta
settings.setdefault('dpi',800)
period=settings.get('period',3)
if period not in range(4):period=3
names=['Heute','Diese Woche','Dieser Monat','Insgesamt']
fields='verified unreachable episodes latency_sum tcp_count awake down up wifi lan travel checks failed rsum rn nsum nn lost sent'.split()
groups=('keys','apps','clicks')
def blank():
 return {**dict.fromkeys(fields,0),**{f:Counter() for f in groups}}
def newday(day):
 global totals,keys,apps,clicks,current,previous_clicks,previous_travel
 current=day
 totals=days.setdefault(day,blank())
 for f in fields:totals.setdefault(f,0)
 for f in groups:totals[f]=Counter(totals.get(f,{}))
 keys,apps,clicks=[totals[f] for f in groups]
 previous_clicks=clicks.total();previous_travel=totals['travel']
def record_hour(hr):
 global previous_clicks,previous_travel
 count=clicks.total();distance=totals['travel']
 if count!=previous_clicks or distance!=previous_travel:
  pair=totals.setdefault('hourly',{}).setdefault(hr,[0,0.0])
  pair[0]+=count-previous_clicks;pair[1]+=distance-previous_travel
  previous_clicks=count;previous_travel=distance
def net_add(row,n,r):
 row['checks']+=1
 if n<0:row['failed']+=1
 else:row['nsum']+=n;row['nn']+=1
 if r>=0:row['rsum']+=r;row['rn']+=1
def upgrade():
 record=load(statsfile,{}) if not test else {}
 return record.get('since',stamp()),record.get('days',{})
since,days=upgrade()
newday(stamp()[:10])
def start_day(p,d):
 return (d,d-timedelta(days=d.weekday()),d.replace(day=1),date.min)[p].isoformat()
def aggregate(p):
 firstdate=start_day(p,date.fromisoformat(current))
 result=blank()
 for dt,bucket in days.items():
  if firstdate<=dt<=current:
   for f in fields:result[f]+=bucket.get(f,0)
   for f in groups:result[f].update(bucket.get(f,{}))
 return result
def rollover():
 global pro
 now=stamp()
 record_hour('23' if now[:10]!=current else now[11:13]);now=now[:10]
 if now!=current:
  newday(now);pro=licensing.active(licence);read_journal();persist()
def meters(row):
 value=row['travel']*0.0254/settings['dpi']
 return dec(f'{value/1000:.2f} km' if value>=1000 else f'{value:.2f} m')
mouse_names=['Links','Rechts','Mitte','Seitentaste 1','Seitentaste 2']
mouse_on=False
pressed=set()
class Device(C.Structure):
 _fields_=[('page',W.WORD),('type',W.WORD),('flags',D),('target',P)]
packet=buf(64)
def keyboard_enabled():
 return settings['keys'] and not paused and not locked and not test
def sync_device():
 global registered,mouse_on
 enabled=settings['mouse'] and not paused and not locked and not test
 if enabled!=mouse_on:
  device=Device(1,2,0x100 if enabled else 1,hwnd if enabled else None)
  if u.RegisterRawInputDevices(ref(device),1,C.sizeof(device)):mouse_on=enabled
  else:settings['mouse']=False;event('Mausstatistik nicht verfügbar')
 pressed.clear()
 if keyboard_enabled()!=registered:
  device=Device(1,6,0x100 if keyboard_enabled() else 1,hwnd if keyboard_enabled() else None)
  if u.RegisterRawInputDevices(ref(device),1,C.sizeof(device)):registered=keyboard_enabled()
  else:settings['keys']=False;event('Tastenzähler nicht verfügbar')
def add_mouse(flags,dx,dy):
 if flags:
  for i,key in enumerate(mouse_names):
   if flags & (1<<(2*i)):clicks[key]+=1
 if dx or dy:totals['travel']+=math.hypot(dx,dy)
def count_input(handle):
 if paused or locked:return
 length=D(64)
 size=u.GetRawInputData(P(handle),0x10000003,packet,ref(length),24)
 if size==48 and mouse_on and read('I',packet,0)[0]==0:
  flags,buttons,x,y=read('<H2xH6xii',packet,24)
  if flags&1:x=y=0
  add_mouse(buttons,x,y)
  return
 if size!=40 or not keyboard_enabled():return
 scan,flags,_,vk=read('HHHH',packet,24)
 if not scan or vk==255 or scan>=128:return
 code=str(scan+128*bool(flags&2))
 if flags&1:pressed.discard(code)
 elif code not in pressed:
  pressed.add(code);keys[code]+=1
def keyname(code):
 n=int(code);label=C.create_unicode_buffer(64)
 if u.GetKeyNameTextW(((n&127)<<16)|((n>>7)<<24),label,64):return label.value
 return 'Taste '+code
def tick_time():
 global last_tick
 now=awake();elapsed=max(0,now-last_tick);last_tick=now
 if paused:return
 totals['awake']+=elapsed
 global game_now
 game_now=''
 if locked or not (settings['apps'] or settings['games']) or elapsed>5:return
 fg=foreground()
 if fg and settings['games']:game_now=games.game_name(front_path)
 if fg and settings['apps']:apps[fg]+=elapsed
def persist():
 record_hour(stamp()[11:13] if current==stamp()[:10] else '23')
 save(statsfile,{'since':since,'days':days,'version':5})
def journal_path(tag):return data/(tag+'-'+stamp()[:10]+'.csv')
events=deque(maxlen=3000)
drops=0
def read_journal():
 global drops
 import gzip
 events.clear();now=date.fromisoformat(stamp()[:10])
 # Expired Pro never deletes what was already collected.
 keep=400 if pro or settings.get('had_pro') else 14
 for path in sorted(data.glob('*.csv*')):
  if path.name.startswith('Events-'):
   with path.open(encoding='utf-8-sig',errors='replace') as f:
    next(f,None)
    for line in f:
     if ';' in line:events.appendleft(line.strip().split(';',1))
   continue
  if not path.name.startswith(('WiFi-','Connection-')):continue
  try:age=(now-date.fromisoformat(path.name.split('-',1)[1][:10])).days
  except ValueError:continue
  if age>keep:path.unlink(missing_ok=True)
  elif age>1 and path.name.endswith('.csv'):
   packed=path.with_name(path.name+'.gz');part=packed.with_suffix('.tmp')
   part.write_bytes(gzip.compress(path.read_bytes(),6));part.replace(packed);path.unlink()
def append(tag,header,line):
 path=journal_path(tag)
 with path.open('a',encoding='utf-8-sig') as f:
  if f.tell()==0:f.write('Time;'+header+'\n')
  f.write(stamp()+';'+line+'\n')
def event(msg):
 msg=T(msg)
 events.appendleft((stamp(),msg))
 append('Events','Event',msg)
last_notice={}
messages={}
def rule(key,bad,msg):
 if not bad:
  first.pop(key,None);last_notice.pop(key,None);messages.pop(key,None)
  if key in sent:sent.remove(key);event(key+' wieder im Normalbereich')
  return
 now=awake()
 if now-first.setdefault(key,now)<settings['limits'][3]-0.08:return
 messages[key]=msg
 new=key not in sent
 if new:sent.add(key);event(msg)
 if settings['alerts'] and (new or now-last_notice.get(key,-1e9)>=300):
  last_notice[key]=now
  if not new:event('Erinnerung · '+msg)
  if not test:notify(key,msg if new else 'Weiterhin · '+msg)
silent=[False,False];last_probe=0,0
def note_probe(pair,ok):
 # Entries: Cloudflare, Google, TCP. None means not tested.
 global tcp_mode,last_probe
 now=awake();before=totals['lost'],totals['sent']
 if ok and (pair is None or tcp_mode and max(pair)<0):
  # ICMP is filtered: the unanswered pings just before were not lost on this line.
  while probes and probes[-1][3] is None and True not in probes[-1][1:3]:
   n=probes.pop()[1:3].count(False);totals['lost']-=min(n,totals['lost']);totals['sent']-=min(n,totals['sent'])
  if not tcp_mode:tcp_mode=True;event('Messung über TCP · Ping-Ziele antworten nicht')
  probes.append((now,None,None,True));totals['sent']+=1
 elif pair is None:probes.append((now,None,None,False));totals['sent']+=1;totals['lost']+=1
 else:
  if tcp_mode and max(pair)>=0:tcp_mode=False;event('Ping wieder verfügbar')
  # A target that stays silent while the other one answers is not our line.
  # Its failed tests are blanked for good, so they cannot count as loss later on.
  entry=[now,pair[0]>=0,pair[1]>=0,None]
  for i in (0,1):
   last=list(probes)[-2:]
   if pair[i]>=0:silent[i]=False
   elif not silent[i] and pair[1-i]>=0 and len(last)==2 and all(p[1+i] is False and p[2-i] for p in last):
    silent[i]=True
    for j in (-2,-1):
     old=list(probes[j]);old[1+i]=None;probes[j]=tuple(old)
    totals['lost']-=min(2,totals['lost']);totals['sent']-=min(2,totals['sent'])
   if silent[i]:entry[1+i]=None
   else:totals['sent']+=1;totals['lost']+=pair[i]<0
  probes.append(tuple(entry))
 last_probe=max(0,totals['lost']-before[0]),max(0,totals['sent']-before[1])
def packet_loss():
 rows=[p for p in probes if awake()-p[0]<60][-30:]
 failed=total=0
 for i in (1,2,3):
  seen=[p for p in rows if p[i] is not None]
  total+=len(seen);failed+=sum(not p[i] for p in seen)
 return failed,total,len(rows)
def update(result):
 global drops,offline,link,quality,router,cf,google,net,loss,jitter,last_bytes,down,up,info,status,when
 rollover()
 global method,settling,fail_streak
 link,(router,cf,google),quality=result[:3]
 method=result[3] if len(result)>3 else 'Ping'
 pair=result[4] if len(result)>4 else (cf,google) if method=='Ping' else None
 kind,desc,speed,gw,inc,out=link
 now=awake();when=stamp()[-8:]
 if last_bytes:
  delta=now-last_bytes[0]
  if kind==last_bytes[1] and 0<delta<6:
   a=max(0,inc-last_bytes[2]);b=max(0,out-last_bytes[3])
   totals['down']+=a;totals['up']+=b;down=a*8e-6/delta;up=b*8e-6/delta
   if kind!='Offline':totals['wifi' if kind=='WLAN' else 'lan']+=delta
  else:down=up=0
 last_bytes=(now,kind,inc,out)
 net=min((v for v in (cf,google) if v>=0),default=-1)
 # After start or standby the adapter may still be connecting.
 if net>=0:settling=0
 waiting=net<0 and now<settling
 if not waiting:
  net_add(totals,net,router)
  totals['verified']+=1
  if net<0:totals['unreachable']+=1
  else:totals['latency_sum']+=net
  if method=='TCP':totals['tcp_count']+=1
  note_probe(pair,net>=0)
 samples.append((now,net,router))
 recent=[v for t,v,_ in samples if now-t<60][-30:]
 failed,tested,rounds=packet_loss()
 loss=100*failed/max(1,tested)
 diffs=[abs(x-y) for x,y in zip(recent,recent[1:]) if min(x,y)>=0]
 jitter=sum(diffs)/max(1,len(diffs))
 lan,delay,pct,_=settings['limits']
 slow=kind=='LAN' and 0<speed<lan
 high=delay>0 and net>=delay
 weak=kind=='WLAN' and 0<=quality<settings['wifi']
 # Single lost packets need half a minute of data before they mean anything.
 lost=pct>0 and loss>=pct and (rounds>=15 or rounds>=5 and -1 in recent)
 fail=net<0
 fail_streak=fail_streak+1 if fail and not waiting else 0
 if fail_streak>=2 and not offline:
  offline=True;drops+=1;totals['episodes']+=1
  event('LAN/WLAN getrennt' if kind=='Offline' else 'Kein externer Verbindungsaufbau möglich')
 elif not fail and offline:offline=False;event('Externe Verbindung wieder möglich')
 local_bad=router>20 or router<0
 if router>20 and (len(samples)==1 or samples[-2][2]<=20):
  event(f'Router-Spitze · {router} ms · {kind} {speed} Mbit/s')
 if high and (len(samples)==1 or samples[-2][1]<delay):
  event(f'Latenzspitze · {method} {net} ms · Router {ms(router)} · ↑ {up:.1f} Mbit/s')
 rule('Verbindung',fail and not waiting,'Lokale Netzverbindung getrennt.' if kind=='Offline' else 'Beide externen Verbindungstests fehlgeschlagen. Router: '+ms(router))
 rule('LAN',slow,f'Nur {speed} Mbit/s am LAN-Port. Prüfe Kabel und Anschluss.')
 rule('WLAN',weak,f'WLAN-Signal bei {quality} %.')
 rule('Latenz',high,f'{method} bei {net} ms. Router: {ms(router)}.')
 rule('Fehltests',lost and not fail,f'{failed} von {tested} Testpaketen in der letzten Minute verloren.')
 status,info=next((a,b) for cond,a,b in [
 (waiting,'Verbindung wird aufgebaut','Nach Start oder Standby wartet die App bis zu 45 Sekunden auf das Netz.'),
 (kind=='Offline','Netz getrennt','Kein aktiver LAN- oder WLAN-Adapter.'),
 (slow,'LAN unter der Grenze','Prüfe Stecker, Kabel und Router-Port.'),
 (weak,'Schwaches WLAN','Prüfe Abstand zum Router und Hindernisse.'),
 (fail,'Externe Tests fehlgeschlagen','Router antwortet. Andere Internetdienste können funktionieren.' if router>=0 else 'Auch der Router antwortet nicht. Prüfe die lokale Verbindung.'),
 (local_bad,'Router prüfen','Der Router reagiert spät oder gar nicht. Das kann auch an einer Ping-Begrenzung liegen.'),
 (high or lost,'Hohe Latenz' if high else 'Fehltests erhöht','Der Router reagiert schnell. Prüfe Auslastung und Anbieter.'),
 (method=='TCP','Internet erreichbar','Ping ohne Antwort. Angezeigt wird die Zeit für den TCP-Verbindungsaufbau auf Port 443.'),
 (min(cf,google)<0,'Ein Ziel ohne Antwort','Nur ein Internetziel reagiert. Das allein belegt keinen Ausfall.'),
 (True,'Verbindung stabil','Router und beide Internetziele antworten.')] if cond)
 if waiting:return
 append('Connection','Type;Mbit_s;Router_ms;Method;Latency_ms;Loss_60s_Percent;Down_Mbit_s;Up_Mbit_s;Lost;Sent',
        f'{kind};{speed};{router};{method};{net};{loss:.1f};{down:.2f};{up:.2f};{last_probe[0]};{last_probe[1]}')
 if kind=='WLAN':append('WiFi','Mbit_s;Signal_Percent',f'{speed};{quality}')
 if tracker.sample(now,stamp(),game_now if settings['games'] else '',kind,net,router,down,up,*last_probe):save_sessions()
class Note(C.Structure):
 _fields_=[('size',D),('window',P),('id',D),('flags',D),('callback',D),('icon',P),('tip',C.c_wchar*128),('state',D),('mask',D),('body',C.c_wchar*256),('timeout',D),('title',C.c_wchar*64),('style',D),('guid',C.c_byte*16),('large',P)]
def tray():
 note.flags=7;note.tip=(NAME+'  •  '+T('Pausiert' if paused else status)+('' if paused or net<0 else '  •  '+ms(net)))[:127]
 if not sh.Shell_NotifyIconW(1,ref(note)):sh.Shell_NotifyIconW(0,ref(note))
notice='';notice_ok=True
def deliver(title,msg,is_test):
 import subprocess
 try:
  p=subprocess.run([sys.executable,str(Path(__file__).resolve()),'--toast',title,msg],creationflags=0x08000000,timeout=10)
  code=p.returncode
 except Exception:
  log();code=1
 if not test:u.PostMessageW(P(hwnd),0x8103,code,1 if is_test else 0)
def notify(title,msg):
 global notice,notice_ok
 if test:return
 demo=title=='Testmeldung'
 if demo:notice='Wird gesendet …';notice_ok=True
 pool.submit(deliver,NAME+' · '+T(title),T(msg),demo)
def toast_result(code,demo):
 global notice,notice_ok
 notice_ok=code==0
 if code==0:notice='An Windows gesendet. Mit Win + N prüfen.'
 elif code in (11,12,13,14):notice='Windows blockiert Meldungen für '+NAME+'.'
 else:notice='Windows konnte die Meldung nicht senden.'
 event(('Testmeldung' if demo else 'Benachrichtigung')+' · '+notice)
 refresh()
pool=ThreadPoolExecutor(6)
read_journal()
for text in repaired:event(text.replace('settings ','Einstellungen ').replace('totals ','Statistik '))
last_tick=awake();last_save=last_tick;next_ping=0;job=None;last_bytes=None
samples=deque(maxlen=61);probes=deque(maxlen=61);sent=set();first={}
SETTLE=45;settling=awake()+SETTLE;fail_streak=0;tcp_mode=False
offline=paused=registered=locked=False
game_now='';sessionfile=data/'sessions.json' if test else home/'sessions.json'
tracker=games.Tracker(load(sessionfile,{}).get('sessions',[]) if not test else [])
def save_sessions():save(sessionfile,{'sessions':tracker.sessions})
method='';status='Messung startet';info='';when='';quality=net=router=cf=google=-1;down=up=loss=jitter=0
link=('Offline','',0,None,0,0)
def collect():
 global job
 finished,job=job,None
 if not paused:update(finished.result());tray()
 if visible() and page in (0,3,7) and not editing:refresh()
next_update=awake()+60;update_info=None
def check_update():
 # Only reads a small version file. Nothing is downloaded or sent automatically.
 global update_info
 from urllib.request import urlopen
 from urllib.parse import urlparse
 try:
  if not brand['update_url'].startswith('https://'):return
  with urlopen(brand['update_url'],timeout=10) as f:info=json.loads(f.read(4096))
  part=lambda v:tuple(map(int,v.split('.')))
  if part(info['version'])>part(brand['version']) and urlparse(info['url']).scheme=='https' and urlparse(info['url']).hostname==urlparse(brand['update_url']).hostname:
   update_info=str(info['version'])[:20],info['url']
 except Exception:pass
# Discord shows a card in the user's profile, only if the switch is on. The user picks the values and
# the line they appear in. Addresses, provider, network and device names are never part of it.
rich=discord.Presence(brand.get('discord_id',''));rich_job=None;next_rich=0.;rich_sent=-9.;opened=int(time.time())
RICH=[('game','Aktuelles Spiel',1),('ping','Ping',1),('loss','Paketverlust',1),('status','Verbindungsstatus',2),('link','Anschluss',2),('spikes','Ping-Spitzen im Spiel',0),
 ('awake','PC-Laufzeit',0),('keys','Tastendrücke',0),('topkey','Häufigste Taste',0),('clicks','Mausklicks',0),('travel','Mausstrecke',0),('topapp','Meistgenutzte App',0),('traffic','Übertragen',0),('outages','Störungen',0)]
TOTALS=('awake','keys','topkey','clicks','travel','topapp','traffic','outages')
def rich_place(key):
 "0 hidden, 1 or 2 for the line."
 value=settings.get('rich',{}).get(key) if isinstance(settings.get('rich'),dict) else None
 return value if value in (0,1,2) else next(n for k,_,n in RICH if k==key)
def rich_period():return settings.get('rich_period') if settings.get('rich_period') in range(4) else 3
def rich_playing():return tracker.current if settings['games'] and tracker.current and awake()-tracker.seen<30 else None
def rich_values():
 "Text for every value that can be shown right now."
 now=awake();out={};play=rich_playing()
 if play:out['game']=play['game'][:60];out['spikes']='Keine Spitzen' if not play['spikes'] else '1 Spitze' if play['spikes']==1 else num(play['spikes'])+' Spitzen'
 recent=[v for t,v,_ in samples if now-t<30 and v>=0]
 if samples:
  out['ping']='Ping '+(ms(round(sum(recent)/len(recent))) if recent else '–')
  out['loss']=dec(f'{loss:.0f}' if loss>=10 or not round(loss,1) else f'{loss:.1f}')+' % Verlust'
 out['status']=status
 if link[2]>0:out['link']=T(link[0])+' '+rate(link[2])
 row=aggregate(rich_period())
 if row['awake']>=60:out['awake']='PC '+(f"{int(row['awake'])//3600} h" if row['awake']>=36000 else f"{int(row['awake'])//3600} h {int(row['awake'])//60%60} min" if row['awake']>=3600 else f"{int(row['awake'])//60} min")
 if row['keys']:out['keys']=num(row['keys'].total())+' Tastendrücke';out['topkey']='Häufigste Taste '+T(keyname(row['keys'].most_common(1)[0][0]))
 if row['clicks'].total():out['clicks']=num(row['clicks'].total())+' Klicks'
 if row['travel']:out['travel']='Maus '+meters(row)
 if row['apps']:out['topapp']='Meistens in '+row['apps'].most_common(1)[0][0][:40]
 if row['down']+row['up']:out['traffic']=bytestr(row['down']+row['up'])+' übertragen'
 out['outages']=num(row['episodes'])+(' Störung' if row['episodes']==1 else ' Störungen')
 return {k:T(v) for k,v in out.items()}
def rich_groups(n,values):
 groups=[]
 for key,_,_ in RICH:
  if rich_place(key)!=n or key not in values:continue
  if groups and len('  ·  '.join([values[k] for k in groups[-1]]+[values[key]]))<=40 and (key in TOTALS)==(groups[-1][0] in TOTALS):groups[-1].append(key)
  else:groups.append([key])
 return groups
def rich_line(n,values):
 "What does not fit next to each other takes turns, every 15 seconds."
 groups=rich_groups(n,values)
 if not groups:return ''
 group=groups[int(awake()//15)%len(groups)];parts=[values[k] for k in group]
 if group[0] in TOTALS:parts.append(T(names[rich_period()]))
 return '  ·  '.join(parts)[:128]
def rich_card():
 play=rich_playing();values=rich_values()
 lines=[T('Messung pausiert')] if paused else [t for t in (rich_line(1,values),rich_line(2,values)) if t]
 mood='paused' if paused else 'good' if not samples or status in ('Verbindung stabil','Internet erreichbar','Ein Ziel ohne Antwort') else 'warn'
 card={'name':NAME,'type':3,'assets':{'large_image':'nervus','large_text':NAME+' · Made by Synapse Labs','small_image':mood,'small_text':T('Pausiert' if paused else status)}}
 if lines:card.update(details=lines[0],status_display_type=2)
 if len(lines)>1:card['state']=lines[1]
 if settings['rich_timer']:card['timestamps']={'start':int(time.mktime(time.strptime(play['start'],'%Y-%m-%d %H:%M:%S'))) if play and rich_place('game') else opened}
 if settings['rich_button']:card['buttons']=[{'label':T(NAME+' holen')[:32],'url':brand['website']}]
 return card
def rich_state():
 if not brand.get('discord_id'):return 'Bald verfügbar'
 return 'Ausgeschaltet' if not settings['discord'] else 'Verbunden' if rich.connected else 'Wartet auf Discord'
def rich_soon():
 "A changed choice shows up quickly, but never more than five times in 20 seconds."
 global next_rich
 next_rich=max(awake(),rich_sent+4.2)
def rich_step(now):
 # Discord allows five updates in 20 seconds, one every 15 is plenty.
 global rich_job,next_rich,rich_sent
 if not brand.get('discord_id') or now<next_rich or rich_job and not rich_job.done():return
 want=settings['discord']
 if want or rich.file:rich_job=pool.submit(rich.update,rich_card() if want else None);rich_sent=now
 next_rich=(now//15+1)*15+.2
def tick():
 global next_ping,job,last_save,next_update
 rollover();tick_time();now=awake()
 if now-last_save>=30:persist();last_save=now
 if job and job.done():collect()
 if not paused and not job and now>=next_ping:
  job=pool.submit(measure);next_ping=now+1.95;u.SetTimer(P(hwnd),2,125,None)
 if not test:rich_step(now)
 if brand['update_url'] and not packaged and not test and now>=next_update:next_update=now+86400;pool.submit(check_update)
 if visible() and not paused and page in (0,1,2,4,6,9) and not motion:refresh()


# Synapse Labs desktop components. All dimensions in logical pixels.
BG=0x0C1017;SIDE=0x10151F;CARD=0x161D29;PANEL=0x222D3D;LINE=0x2A3546;MINT=0x54E6BA;BLUE=0x80BBFF;GOLD=0xFFBD79;LILAC=0xBDA3FF;RED=0xFF897E;WHITE=0xF5F7FC;DIM=0xA7B5C9;FAINT=0x8495AC
ACCENT=0x173A39
u.SetProcessDPIAware()
DPI_SCALE=max(1,u.GetDpiForSystem()/96)
if test:DPI_SCALE=float(os.getenv('NW_SCALE','1'))
scale=DPI_SCALE
def px(n):return round(n*scale)
WIDTH=min(px(1172),u.GetSystemMetrics(0)-20);HEIGHT=min(px(708),u.GetSystemMetrics(1)-90)
if test:WIDTH=px(1172);HEIGHT=px(708)
# Everything is laid out in logical units. Cards reflow, the rail collapses, the body scrolls.
OX=OY=0
LW=LH=0;RAIL=206;MARGIN=24;LEFT=230;CW=916;HEAD=106;FOOT=54;BH=548
scroll=0.;scroll_max=0.;rows=10;clip=None;tip=None;bar=None;mouse=(0,0);wheel_rest=0.
sliders={};edits={}
def origin(x,y):
 global OX,OY
 OX=x;OY=y
def arrange():
 global LW,LH,RAIL,MARGIN,LEFT,CW,HEAD,FOOT,BH
 LW=WIDTH/scale;LH=HEIGHT/scale
 if not settings['ready']:
  RAIL=HEAD=FOOT=0;MARGIN=14;CW=min(680,LW-28);LEFT=(LW-CW)/2;BH=LH;return
 RAIL=206 if LW>=1000 else 64
 MARGIN=24 if LW-RAIL>=600 else 14
 CW=LW-RAIL-2*MARGIN;LEFT=RAIL+MARGIN
 HEAD=154 if page not in (5,8,9) and CW<660 else 106
 FOOT=54;BH=LH-HEAD-FOOT
def body(on):
 # GDI draws the text and GDI+ the shapes, so both need the same clip.
 global clip
 if on:
  origin(LEFT,HEAD-round(scroll*scale)/scale);clip=(RAIL,HEAD,LW,LH-FOOT)
  a,b,c,d=clip
  gd.GdipSetClipRect(graphics,F(a),F(b),F(c-a),F(d-b),0);g.IntersectClipRect(dc,px(a),px(b),px(c),px(d))
 else:
  clip=None;gd.GdipResetClip(graphics);g.SelectClipRgn(dc,None);origin(LEFT,0)
hover=None
gd=C.windll.gdiplus
F=C.c_float
token=U()
class Start(C.Structure):
 _fields_=[('v',D),('cb',P),('thread',I),('codec',I)]
if gd.GdiplusStartup(ref(token),ref(Start(1,None,0,0)),None):raise OSError('GDI+')
logo=P();gd.GdipLoadImageFromFile(str(root/'synapse.png'),ref(logo))
mark=P();gd.GdipLoadImageFromFile(str(root/'logo.png'),ref(mark))
graphics=P()
brushes={};pens={}
def brush(c):
 if c not in brushes:
  b=P();gd.GdipCreateSolidFill(D(c|0xff000000),ref(b));brushes[c]=b
 return brushes[c]
def pen(c,w):
 if (c,w) not in pens:
  p=P();gd.GdipCreatePen1(D(c|0xff000000),F(w),2,ref(p));gd.GdipSetPenLineJoin(p,2);gd.GdipSetPenStartCap(p,2);gd.GdipSetPenEndCap(p,2);pens[c,w]=p
 return pens[c,w]
def begin():
 gd.GdipCreateFromHDC(dc,ref(graphics))
 gd.GdipSetSmoothingMode(graphics,4);gd.GdipSetPixelOffsetMode(graphics,4)
 gd.GdipSetInterpolationMode(graphics,7)
 gd.GdipScaleWorldTransform(graphics,F(scale),F(scale),0)
def end():
 gd.GdipDeleteGraphics(graphics)
def color(c):return ((c&255)<<16)|(c&65280)|(c>>16)
fonts={};hits=[];page=0;offset=0;drag=None;staged=None;editing=None;edit=None;warning=''
tabs=['Übersicht','Tastatur','Apps & Spiele','Netzwerk','Verlauf','Einstellungen','Maus','Berichte','Pro']
NAV=[0]*10
WIN11=sys.getwindowsversion().build>=22000
limits=[2500,1000,100,300,100,100000]
labels=['LAN langsamer als','Externe Latenz ab','Paketverlust ab','Wartezeit','WLAN-Qualität unter']
units=['Mbit/s','ms','%','s','%']
accents=[MINT,BLUE,LILAC,GOLD,BLUE]
def limit(i):return staged if drag==i and staged is not None else settings['limits'][i] if i<4 else settings['wifi' if i==4 else 'dpi']
def set_limit(i,n):
 if i<4:settings['limits'][i]=n
 else:settings['wifi' if i==4 else 'dpi']=n

# Optional studio view. Only the current process loads the bundled font.
studio=settings['studio'] and '--classic' not in sys.argv
if test:studio='--classic' not in sys.argv
fontactive=False
def palette():
 global BG,SIDE,CARD,PANEL,LINE,MINT,BLUE,GOLD,LILAC,RED,WHITE,DIM,FAINT,ACCENT,accents,fontactive
 if studio and not fontactive:
  fontactive=bool(g.AddFontResourceExW(str(root/'Manrope.ttf'),16,None))
 if studio:
  BG,SIDE,CARD,PANEL,LINE=0x0C1011,0x101516,0x171C1E,0x222B2C,0x303A3A
  MINT,BLUE,GOLD,LILAC,RED=0x83F0CD,0x97CFE3,0xF5C78D,0xB3C5FF,0xFF9480
  WHITE,DIM,FAINT,ACCENT=0xF6F8F5,0xABB9B9,0x859995,0x203D36
 else:
  BG,SIDE,CARD,PANEL,LINE=0x0C1017,0x10151F,0x161D29,0x222D3D,0x2A3546
  MINT,BLUE,GOLD,LILAC,RED=0x54E6BA,0x80BBFF,0xFFBD79,0xBDA3FF,0xFF897E
  WHITE,DIM,FAINT,ACCENT=0xF5F7FC,0xA7B5C9,0x8495AC,0x173A39
 accents=[MINT,BLUE,LILAC,GOLD,BLUE]
palette()
def word(x,y,text,size,ink=0xA1B3B0):
 key=('mono',size)
 if key not in fonts:fonts[key]=g.CreateFontW(-px(size),0,0,0,500,0,0,0,1,0,0,5,0,'Cascadia Mono' if WIN11 else 'Consolas')
 g.SelectObject(dc,P(fonts[key]));g.SetTextColor(dc,color(ink))
 rect=W.RECT(px(x+OX),px(y+OY),px(x+OX+500),px(y+OY+size+9))
 u.DrawTextW(dc,T(text),-1,ref(rect),0x824)
# The contour waves are decoration, independent of the measured network plot.
wave_t=0.;wave_at=0.;waving=False;hero_h=178;backdrop=None
def calm():
 "Windows setting 'Animation effects' is off."
 enabled=I(1)
 return bool(u.SystemParametersInfoW(0x1042,0,ref(enabled),0) and not enabled.value)
def wave_step():
 global wave_t,wave_at
 now=time.perf_counter();wave_t+=min(.1,max(0.,now-wave_at));wave_at=now
def waves(x,span,mid,grow,lines,inks,width=.9):
 # Smooth curves need few points, so a frame stays cheap.
 n=max(8,min(20,round(span/34)));step=1/n;third=step/3;sin=math.sin;cos=math.cos
 swell=1+.10*sin(wave_t*.43)
 for i in range(lines):
  t=i/(lines-1);a=t*3.1-1.6-wave_t*.62;b=-2.1*t+wave_t*.37;low=mid+((t-.5)*60+4)*grow;pts=[]
  for j in range(n+1):
   f=j*step;p=f*8.6+a;q=f*13.4+b;r=12+f*35;sp=sin(p)*swell
   y=low+(sp*r+cos(q)*13)*grow;d=(cos(p)*swell*8.6*r+35*sp-174.2*sin(q))*grow*third
   if j:pts+=(x+(f-third)*span+OX,y-d+OY)
   pts+=(x+f*span+OX,y+OY)
   if j<n:pts+=(x+(f+third)*span+OX,y+d+OY)
  gd.GdipDrawBeziers(graphics,pen(inks[i],width),(F*len(pts))(*pts),len(pts)//2)
wave_inks=[]
def drop_backdrop():
 global backdrop
 if backdrop:
  handle,image,original,*_=backdrop;g.SelectObject(handle,P(original));g.DeleteObject(P(image));g.DeleteDC(handle);backdrop=None
def hero(hh,fresh=True):
 "The card with the live ping. Between full draws only the waves and the text are renewed."
 global hero_h,backdrop,wave_inks
 hero_h=hh;a,b,w,h=px(OX),px(OY),px(CW)+2,px(hh)+2
 if fresh:
  panel(0,0,CW,hh,22,0x121F1D,0x2D4740)
 else:g.BitBlt(dc,a,b,w,h,backdrop[0],0,0,0xCC0020)
 p=P();gd.GdipCreatePath(0,ref(p))
 for x,y,angle in ((2,2,180),(CW-42,2,270),(CW-42,hh-42,0),(2,hh-42,90)):
  gd.GdipAddPathArc(p,F(OX+x),F(OY+y),F(40),F(40),F(angle),F(90))
 gd.GdipClosePathFigure(p);gd.GdipSetClipPath(graphics,p,1)
 gd.GdipDeletePath(p);grow=hh/178
 if fresh:
  halo=P();path=P()
  gd.GdipCreatePath(0,ref(path));gd.GdipAddPathEllipse(path,F(OX+CW*.405),F(OY+hh/2-172*grow),F(CW*.754),F(344*grow))
  gd.GdipCreatePathGradientFromPath(path,ref(halo))
  gd.GdipSetPathGradientCenterColor(halo,D(0xff20463f))
  rim=D(0xff121f1d);one=I(1)
  gd.GdipSetPathGradientSurroundColorsWithCount(halo,ref(rim),ref(one))
  gd.GdipFillPath(graphics,halo,path)
  gd.GdipDeleteBrush(halo);gd.GdipDeletePath(path)
  if not test:
   if backdrop and backdrop[3:]!=(w,h):drop_backdrop()
   if not backdrop:
    from struct import pack
    handle=P(g.CreateCompatibleDC(dc));ptr=P();image=api(g,'CreateDIBSection',P,P,P,D,P,P,D)(dc,pack('<IiiHHIIiiII',40,w,-h,1,32,0,0,0,0,0,0),0,ref(ptr),None,0)
    if handle and image:backdrop=handle,image,g.SelectObject(handle,P(image)),w,h
   if backdrop:gd.GdipFlush(graphics,1);g.BitBlt(backdrop[0],0,0,w,h,dc,a,b,0xCC0020)
 if waving:wave_step()
 if not wave_inks:wave_inks=[blend(0x77F1C7,0x132620,.09+.70*(1-i/39)**2) for i in range(40)]
 start=CW*(.367 if CW>=560 else .46);span=CW-start+20
 waves(start,span,hh/2,grow,40,wave_inks)
 # Feather the left edge with a local gradient.
 patch=P();fade=span*.33
 point1=(F*2)(OX+start-5,OY);point2=(F*2)(OX+start+fade,OY)
 gd.GdipCreateLineBrush(ref(point1),ref(point2),D(0xFF121F1D),D(0x00121F1D),3,ref(patch))
 gd.GdipFillRectangle(graphics,patch,F(OX+start-5),F(OY+2),F(fade+4),F(hh-4))
 gd.GdipDeleteBrush(patch)
 a,b,c,d=clip;gd.GdipSetClipRect(graphics,F(a),F(b),F(c-a),F(d-b),0)
 good=not paused and status in ('Verbindung stabil','Internet erreichbar','Ein Ziel ohne Antwort')
 tone=MINT if good else GOLD;lift=(hh-178)/2
 box(21,25+lift,7,7,tone,3.5);word(37,18+lift,'LIVE-LATENZ' if method=='TCP' else 'LIVE-PING',12,tone)
 txt(18,43+lift,ms(net) if not paused else '–',51,WHITE,True,min(368,CW-30))
 txt(22,123+lift,('Pausiert' if paused else status)+'    ·    Router '+ms(router),14,DIM,False,min(400,CW-40))
 return tone
def uncovered():
 "True if at least a part of the card can be seen."
 for f in (.3,.6,.95):
  y=min(LH-FOOT-4,max(HEAD+4,HEAD-scroll+hero_h*f));pt=W.POINT(px(LEFT+CW*f),px(y));u.ClientToScreen(P(hwnd),ref(pt))
  if u.WindowFromPoint(pt)==hwnd:return True
 return False
def wave_start():
 "Every full draw of the overview restarts the clock if it is not running."
 global waving,wave_at
 if waving or test or page or paused or locked or not settings['ready'] or not backdrop or not visible() or calm() or not uncovered():return
 waving=True;wave_at=time.perf_counter();u.SetTimer(P(hwnd),4,30,None)
def wave_stop():
 global waving
 if waving:u.KillTimer(P(hwnd),4);waving=False
def wave_frame():
 if page or paused or locked or not dc or not backdrop or not settings['ready'] or not visible() or scroll>=hero_h or not uncovered():wave_stop();return
 if motion or splash:return
 begin();body(True)
 try:hero(hero_h,False);a=px(OX);b=px(OY)
 finally:
  body(False)
  if tip:bubble()
  end()
 top=max(b,px(HEAD));low=min(b+px(hero_h)+2,px(LH-FOOT))
 target=P(u.GetDC(P(hwnd)))
 g.BitBlt(target,a,top,px(CW)+2,low-top,dc,a,top,0xCC0020);u.ReleaseDC(P(hwnd),target)

# Opening animation, drawn from the shapes of the logo: the tile appears, the two bars grow,
# the synapse connects and fires, then the logo moves to its place in the window.
splash=None;logo_at=(23,31,36,0)
FIRE=.72;LEAVE=1.42;DONE=1.95
def ease(e,a,b):
 "0 to 1 between two moments, soft at the end."
 n=max(0.,min(1.,(e-a)/(b-a)));return 1-(1-n)**3
def glide(e,a,b):
 n=max(0.,min(1.,(e-a)/(b-a)));return n*n*n*(n*(6*n-15)+10)
def rounded(x,y,w,h,r):
 p=P();gd.GdipCreatePath(0,ref(p));d=min(w,h,2*r)
 if d>0:
  for a,t,angle in ((x,y,180),(x+w-d,y,270),(x+w-d,y+h-d,0),(x,y+h-d,90)):gd.GdipAddPathArc(p,F(a),F(t),F(d),F(d),F(angle),F(90))
  gd.GdipClosePathFigure(p)
 return p
def emblem(cx,cy,size,opacity=1.,left=1.,right=1.,node=1.,link=1.):
 "The logo in its own 512 grid, see Logo/Nervus-Logo.svg."
 state=D();gd.GdipSaveGraphics(graphics,ref(state));z=size/512
 gd.GdipTranslateWorldTransform(graphics,F(cx-size/2),F(cy-size/2),0);gd.GdipScaleWorldTransform(graphics,F(z),F(z),0)
 veil=round(255*opacity)<<24
 def shade(k):
  b=P();one=(F*2)(256+(60-256)/k,256+(20-256)/k);two=(F*2)(256+(450-256)/k,256+(500-256)/k)
  gd.GdipCreateLineBrush(ref(one),ref(two),D(veil|0x2BD4B0),D(veil|0x066A7A),3,ref(b));return b
 tile=shade(1);p=rounded(0,0,512,512,118);gd.GdipFillPath(graphics,tile,p);gd.GdipDeletePath(p);gd.GdipDeleteBrush(tile)
 gd.GdipTranslateWorldTransform(graphics,F(256),F(256),0);gd.GdipScaleWorldTransform(graphics,F(1.08),F(1.08),0);gd.GdipTranslateWorldTransform(graphics,F(-256),F(-256),0)
 pale=P();gd.GdipCreateSolidFill(D(0x94ffffff),ref(pale))
 for x,y,h in ((135,396-226*left,226*left),(307,116,226*right)):
  if h>1:p=rounded(x,y,70,h,35);gd.GdipFillPath(graphics,pale,p);gd.GdipDeletePath(p)
 gd.GdipDeleteBrush(pale)
 if node>0:
  p=P();gd.GdipCreatePath(1,ref(p));r=54*node;far=243.25*link;c=170+far*.70711
  gd.GdipAddPathEllipse(p,F(170-r),F(170-r),F(2*r),F(2*r))
  if link>0:
   gd.GdipAddPathEllipse(p,F(c-54),F(c-54),F(108),F(108));edge=[]
   for j in range(13):
    at=21.3+(far-42.6)*j/12;wide=29+254.34-math.sqrt(max(0.,254.34**2-(at-far/2)**2));edge.append((at,wide))
   if far>60:
    ring=edge+[(at,-wide) for at,wide in reversed(edge)]
    flat=[v for at,wide in ring for v in (170+(at+wide)*.70711,170+(at-wide)*.70711)]
    gd.GdipStartPathFigure(p);gd.GdipAddPathPolygon(p,(F*len(flat))(*flat),len(flat)//2)
  # The gap around the synapse shows the tile again.
  tile=shade(1.08);gap=P();gd.GdipCreatePen2(tile,F(30),0,ref(gap));gd.GdipSetPenLineJoin(gap,2);gd.GdipDrawPath(graphics,gap,p)
  gd.GdipDeletePen(gap);gd.GdipDeleteBrush(tile);gd.GdipFillPath(graphics,brush(0xffffff),p);gd.GdipDeletePath(p)
 gd.GdipRestoreGraphics(graphics,state)
def splash_start():
 global splash,wave_at
 if test or calm():return
 splash=[None,None];wave_at=time.perf_counter();u.SetTimer(P(hwnd),5,15,None)
def splash_release():
 if splash and splash[1]:
  handle,image,original=splash[1];g.SelectObject(handle,P(original));g.DeleteObject(P(image));g.DeleteDC(handle);splash[1]=None
def splash_stop():
 global splash
 if splash is None:return
 u.KillTimer(P(hwnd),5);splash_release();splash=None;refresh()
def splash_draw(e):
 "One picture of the opening animation, e seconds after its start."
 arrange();origin(0,0)
 if e>=LEAVE and not splash[1]:
  # Prepare the finished window once. Its own logo stays empty until the moving one arrives.
  draw();origin(0,0);x,y,size,back=logo_at;begin();box(x-1,y-1,size+2,size+2,back,0);end()
  handle=P(g.CreateCompatibleDC(dc));image=image_buffer(dc)
  if handle and image:
   splash[1]=handle,image,g.SelectObject(handle,P(image));g.BitBlt(handle,0,0,WIDTH,HEIGHT,dc,0,0,0xCC0020)
 origin(0,0);begin()
 try:
  gd.GdipGraphicsClear(graphics,D(0xff000000|BG))
  cx,cy=LW/2,LH/2-44;size=min(148,LH*.24)
  # A faint signal runs through the background once the synapse fires.
  seen=round(ease(e,FIRE,FIRE+.5)*20)/20
  if seen:waves(-10,LW+20,cy,1+LH/1600,14,[blend(MINT,BG,seen*(.05+.17*(1-i/13)**2)) for i in range(14)],1.1)
  for delay in (0,.16):
   n=ease(e,FIRE+delay,FIRE+delay+.62)
   if 0<n<1:
    d=size*(1+.75*n);p=rounded(cx-d/2,cy-d/2,d,d,d*.23+size*.2*n);line=P()
    gd.GdipCreatePen1(D(round(150*(1-n))<<24|MINT),F(2.4-1.6*n),0,ref(line));gd.GdipDrawPath(graphics,line,p);gd.GdipDeletePen(line);gd.GdipDeletePath(p)
  go=glide(e,LEAVE,DONE)
  if go and splash[1]:
   gd.GdipFlush(graphics,1);alpha(dc,0,0,WIDTH,HEIGHT,splash[1][0],0,0,WIDTH,HEIGHT,D(round(255*ease(e,LEAVE,DONE))<<16))
  x,y,small,_=logo_at;grow=ease(e,0,.42);kick=math.sin(math.pi*max(0.,min(1.,(e-FIRE)/.26)))*.045
  emblem(cx+(x+small/2-cx)*go,cy+(y+small/2-cy)*go,(size+(small-size)*go)*(.72+.28*grow+kick),grow,ease(e,.16,.56),ease(e,.24,.64),ease(e,.30,.52),ease(e,.44,FIRE+.04))
  name_=ease(e,FIRE+.02,FIRE+.36)*(1-ease(e,LEAVE-.16,LEAVE));by=ease(e,FIRE+.16,FIRE+.5)*(1-ease(e,LEAVE-.16,LEAVE))
  if name_>.01:txt(0,cy+size/2+22+12*(1-ease(e,FIRE+.02,FIRE+.36)),NAME,40,blend(WHITE,BG,name_),True,LW,1)
  if by>.01:txt(0,cy+size/2+78,'MADE BY SYNAPSE LABS',13,blend(DIM,BG,by),True,LW,1)
 finally:end()
def splash_frame(target):
 now=time.perf_counter()
 if splash[0] is None:splash[0]=now
 e=now-splash[0]
 if e>=DONE:splash_stop();return False
 wave_step();splash_draw(e);g.BitBlt(target,0,0,WIDTH,HEIGHT,dc,0,0,0xCC0020);return True

def dashboard():
 header('Übersicht','')
 two=CW>=680;n=4 if CW>=700 else 2;stats=86 if n==4 else 168
 extra=BH-(178+14+stats+10+(190 if two else 394)+16+48)
 if extra<0:hh=max(150,178+extra) if extra>=-28 else 178;ph=190
 else:hh=178+min(110,extra*.35);ph=min(390,190+(extra-(hh-178))/(1 if two else 2))
 tone=hero(hh)
 counted=settings['keys'] or view['keys']
 cells=[('Paketverlust',percent(view['lost'],view['sent']),0xE9D9,3),('Störungen',num(view['episodes']),0xE7BA,4),('PC-Wachzeit',duration(view['awake']),0xE823,3),
  ('Tastendrücke',num(view['keys'].total()),0xE765,1) if counted else ('Übertragen',bytestr(view['down']+view['up']),0xE8AB,3)]
 w=CW/n
 for i,(label,v,ic,target) in enumerate(cells):
  x=i%n*w;y=hh+14+i//n*82;op=('page',target)
  if i%n:box(x-4,y+17,1,56,LINE,0)
  glyph(x+5,y+5,ic,MINT if hover==op else DIM,15)
  txt(x+37,y+6,label,14,DIM,True,w-45)
  big(x+10,y+33,v,25,MINT if hover==op else WHITE,w-24)
  hit(x,y,w-8,78,op)
 many=max(3,int((ph-58)/41))
 left=('Häufigste Tasten',MINT,1,[(keyname(a),num(b),b) for a,b in view['keys'].most_common(many)],'Noch keine Daten in diesem Zeitraum.') if counted else \
  ('Letzte Ereignisse',MINT,4,[(e[1],e[0][11:16],None) for e in list(events)[:many]],'Noch keine Ereignisse.')
 right=('Apps & Spiele',BLUE,2,[(a,duration(b),b) for a,b in view['apps'].most_common(many)],'Noch keine Daten in diesem Zeitraum.') if settings['apps'] or view['apps'] else \
  ('Letzte Spielrunden',BLUE,7,[(e['game'],dec(f"{e['sum']/max(1,e['n']):.0f}")+' ms',None) for e in tracker.sessions[:many]],'Spiel mindestens drei Minuten, dann steht es hier.' if settings['games'] else 'Ausgeschaltet. Du kannst es in den Einstellungen aktivieren.')
 w=(CW-14)/2 if two else CW
 for i,(title,col,target,items,empty) in enumerate((left,right)):
  x=i*(w+14) if two else 0;top=hh+14+stats+10+(0 if two else i*(ph+14));panel(x,top,w,ph,18)
  txt(x+20,top+14,title,17,WHITE,True,w-90)
  op=('page',target)
  box(x+w-54,top+12,33,33,col if hover==op else PANEL,17);glyph(x+w-49,top+17,0xE72A,BG if hover==op else WHITE,14);hit(x+w-74,top+4,68,46,op)
  if not items:para(x+20,top+78,empty,14,DIM,w-40)
  bars=w>=330;at=w*.39
  for j,(label,value,amount) in enumerate(items):
   y=top+56+j*41
   word(x+20,y+1,f'0{j+1}',12,FAINT)
   txt(x+51,y,label,14,WHITE,True,at-61 if amount and bars else w-180 if amount else w-140)
   if amount and bars:track(x+at,y+10,w-at-150,amount/max(.001,items[0][2]),col,5)
   txt(x+w-122-8,y,value,14,WHITE if amount else DIM,True,110,2)
 top=hh+14+stats+10+(ph if two else 2*ph+14)+16
 op=('page',3);panel(0,top,CW,48,24,CARD if hover!=op else PANEL,LINE)
 box(20,top+20,8,8,tone,4)
 txt(40,top+11,'Pausiert' if paused else status,14,WHITE,True,250 if CW>=780 else CW-270 if CW>=480 else CW-90)
 if CW>=780:txt(300,top+11,f'{link[0]}    /    {rate(link[2])}    /    {method} {ms(net)}    /    {loss:.1f} % Verlust    /    {view["episodes"]} Störungen',14,DIM,False,CW-352,2)
 elif CW>=480:txt(CW-232,top+11,f'{method} {ms(net)}    /    {loss:.1f} % Verlust',14,DIM,False,182,2)
 glyph(CW-43,top+12,0xE72A,tone,15);hit(0,top,CW,48,op)
 return top+48

def font(size,bold=False,symbol=False):
 key=(size,bold,symbol,studio)
 if key not in fonts:fonts[key]=g.CreateFontW(-px(size),0,0,0,(800 if size>=20 else 650) if studio and bold else 600 if bold else 400,0,0,0,1,0,0,5,0,('Segoe Fluent Icons' if WIN11 else 'Segoe MDL2 Assets') if symbol else 'Manrope' if studio and fontactive else 'Segoe UI')
 return fonts[key]
trace=None
def local(text):
 text=T(str(text))
 if german and any(t in text for t in (' %',' Mbit/s',' ms')):
  import re
  text=re.sub(r'(?<=\d)\.(\d{1,2})(?= (?:%|Mbit/s|ms))',r',\1',text)
 return text
def textw(text,size,b=False):
 g.SelectObject(dc,P(font(size,b)));r=W.RECT(0,0,9999,99)
 u.DrawTextW(dc,local(text),-1,ref(r),0xC20)
 return (r.right+1)/scale
def para(x,y,text,size,c,width,b=False,show=True,most=0):
 "Wrapped text, returns its height."
 g.SelectObject(dc,P(font(size,b)));g.SetTextColor(dc,color(c));text=local(text)
 r=W.RECT(px(x+OX),px(y+OY),px(x+OX+width),px(y+OY)+9999);full=r.right
 u.DrawTextW(dc,text,-1,ref(r),0xC10);height=(r.bottom-r.top)/scale
 if most:
  one=W.RECT(0,0,9999,99);u.DrawTextW(dc,'A',-1,ref(one),0xC20);height=min(height,most*one.bottom/scale)
 if show:
  if trace is not None:trace.append((text,x+OX,y+OY,(r.right-r.left)/scale,height,width,clip))
  r.right=full;r.bottom=r.top+round(height*scale);u.DrawTextW(dc,text,-1,ref(r),0x810|(0xA000 if most else 0))
 return height
def big(x,y,text,size,c,width,b=True,least=14):
 "Shrinks long values instead of cutting them."
 fit=next((n for n in range(size,least,-1) if textw(text,n,b)<=width),least)
 txt(x,y+(size-fit)*.6,text,fit,c,b,width)
def txt(x,y,text,size=15,c=None,b=False,width=None,align=0,symbol=False):
 if c is None:c=WHITE
 if width is None:width=max(0,LEFT+CW-OX-x)
 text=str(text) if symbol else local(text)
 if trace is not None and not symbol and text:
  need=W.RECT(0,0,9999,99);g.SelectObject(dc,P(font(size,b)));u.DrawTextW(dc,text,-1,ref(need),0xC20);need=need.right/scale
  trace.append((text,x+OX+(width-need if align==2 else (width-need)/2 if align==1 else 0),y+OY,need,size+6,width,clip))
 g.SelectObject(dc,P(font(size,b,symbol)));g.SetTextColor(dc,color(c))
 r=W.RECT(px(x+OX),px(y+OY),px(x+OX+width),px(y+OY+size+9))
 u.DrawTextW(dc,text,-1,ref(r),0x8000|0x800|0x20|4|align)
def glyph(x,y,key,c=DIM,size=18):
 txt(x,y,chr(key),size,c,False,size+10,1,True)
def box(x,y,w,h,c=None,r=13):
 if c is None:c=CARD
 if w<=0 or h<=0:return
 x+=OX;y+=OY;r=min(w/2,h/2,r);d=r*2
 b=brush(c)
 if r<=0:
  gd.GdipFillRectangle(graphics,b,F(x),F(y),F(w),F(h));return
 if w==h==d:
  gd.GdipFillEllipse(graphics,b,F(x),F(y),F(w),F(h));return
 p=P();gd.GdipCreatePath(0,ref(p))
 for a,t,angle in ((x,y,180),(x+w-d,y,270),(x+w-d,y+h-d,0),(x,y+h-d,90)):
  gd.GdipAddPathArc(p,F(a),F(t),F(d),F(d),F(angle),F(90))
 gd.GdipClosePathFigure(p);gd.GdipFillPath(graphics,b,p);gd.GdipDeletePath(p)
def panel(x,y,w,h,r=15,fill=None,border=None):
 if fill is None:fill=CARD
 if border is None:border=LINE if studio else 0x253040
 box(x,y,w,h,border,r);box(x+1,y+1,w-2,h-2,fill,r-1)
def ln(points,c,width=2):
 if len(points)<2:return
 arr=(F*(len(points)*2))(*(n for x,y in points for n in (x+OX,y+OY)))
 gd.GdipDrawLines(graphics,pen(c,width),arr,len(points))
def hit(x,y,w,h,action):
 a=x+OX;b=y+OY;c=a+w;d=b+h
 if clip:a=max(a,clip[0]);b=max(b,clip[1]);c=min(c,clip[2]);d=min(d,clip[3])
 if c>a and d>b:hits.append((a,b,c,d,action))
def button(x,y,w,title,action,active=False):
 box(x,y,w,34,(0x28514B if active else 0x314056) if action==hover else (ACCENT if active else PANEL),9)
 txt(x,y+5,title,14,MINT if active else WHITE,True,w,1);hit(x,y,w,34,action)
def chip(x,y,w,title,action,active=False):
 box(x,y,w,25,(0x28514B if active else 0x314056) if action==hover else (ACCENT if active else PANEL),8)
 txt(x,y+1,title,13,MINT if active else WHITE,True,w,1);hit(x,y,w,25,action)
def metric(i,title,value,sub,c):
 n=4 if CW>=720 else 2;w=(CW-14*(n-1))/n;x=i%n*(w+14);y=i//n*136
 icons={0:[0xE823,0xE765,0xE71D,0xE962],6:[0xE962,0xE81B,0xE76B,0xE76C],3:[0xE9D9,0xE839,0xE7BA,0xE8AB]}
 panel(x,y,w,122)
 box(x+16,y+14,30,30,blend(c,CARD,.12),9)
 glyph(x+18,y+16,icons[page][i],c,16)
 big(x+56,y+17,title,14,DIM,w-62,least=11)
 big(x+17,y+46,value,27,WHITE,w-28)
 txt(x+17,y+87,sub,13,DIM,False,w-26)
 return x,y,w
def metrics_end():return 138 if CW>=720 else 274
def blend(a,b,t):
 return sum(round(((a>>n)&255)*t+((b>>n)&255)*(1-t))<<n for n in (0,8,16))
def header(title,desc):
 wide=HEAD<120;picker=page not in (5,8,9);pw=min(466,CW-290) if wide else min(CW,520)
 room=CW-pw-16 if picker and wide else CW
 txt(0,23 if studio else 26,title,32 if studio else 28,WHITE,True,room)
 if studio and not desc:word(2,66,'SYNAPSE LABS   /   '+NAME.upper(),11,FAINT)
 else:txt(1,67,desc,14,DIM,False,room)
 if picker:
  left=CW-pw if wide else 0;top=38 if wide else 98
  panel(left,top,pw,44,22 if studio else 12,SIDE,LINE)
  x=left+5
  for i,t in enumerate(names):
   width=[78,125,137,116][i]*(pw-10)/456;op=('period',i)
   if period==i or hover==op:box(x,top+5,width,34,(MINT if studio else ACCENT) if period==i else PANEL,17 if studio else 8)
   txt(x,top+10,t,13 if studio and pw>=340 or pw<420 else 14,(BG if studio else MINT) if period==i else DIM,period==i,width,1)
   hit(x,top+5,width,34,op);x+=width
 body(True)
def bytestr(n):return dec(f'{n/1e9:.2f} GB' if n>=1e9 else f'{n/1e6:.1f} MB')
def percent(a,b,digits=2):return dec(f'{100*a/b:.{digits}f}')+' %' if b else '–'
def image_buffer(target):
 from struct import pack
 desc=pack('<IiiHHIIiiII',40,WIDTH,-HEIGHT,1,32,0,0,0,0,0,0)
 ptr=P()
 return api(g,'CreateDIBSection',P,P,P,D,P,P,D)(target,desc,0,ref(ptr),None,0)

# Idle windows own no animation clock or extra bitmap.
motion=None
surface=None
phase=1.
def clear_motion():
 global surface,motion,phase
 if motion:u.KillTimer(P(hwnd),3)
 if surface:
  handle,image,original=surface
  g.SelectObject(handle,P(original));g.DeleteObject(P(image));g.DeleteDC(handle)
 surface=None;motion=None;phase=1.
def animate(kind,item,previous):
 global motion,surface,phase
 if WIDTH*HEIGHT>4200000 and kind in ('page','theme'):clear_motion();return
 if not dc or (not visible() and '--bench' not in sys.argv) or (test and '--bench' not in sys.argv):return
 if calm() and '--bench' not in sys.argv:return
 clear_motion()
 if kind in ('page','theme'):
  tmp=P(g.CreateCompatibleDC(dc));img=image_buffer(dc)
  if not tmp or not img:
   if tmp:g.DeleteDC(tmp)
   if img:g.DeleteObject(P(img))
   return
  old=g.SelectObject(tmp,P(img))
  g.BitBlt(tmp,0,0,WIDTH,HEIGHT,dc,0,0,0xCC0020)
  surface=tmp,img,old
 phase=0.
 motion=[kind,item,previous,time.perf_counter(),.205 if surface else .165,False,0.]
 u.SetTimer(P(hwnd),3,15,None)
alpha=api(C.windll.msimg32,'AlphaBlend',I,P,I,I,I,I,P,I,I,I,I,D)
def frame(target):
 global phase
 if splash and splash_frame(target):return
 if motion:
  elapsed=min(1.,(time.perf_counter()-motion[3])/motion[4])
  phase=1-(1-elapsed)**3
  if elapsed>=1:clear_motion();refresh()
 if motion and surface:
  if not motion[5]:draw();motion[5]=True
  else:
   # Only the navigation rail moves while the two content views blend.
   if motion[0]=='page':
    original=len(hits);begin()
    try:rail()
    finally:end();del hits[original:]
  work=surface[0]
  start=px(RAIL) if motion[0]=='page' else 0
  if start:g.BitBlt(work,0,0,start,HEIGHT,dc,0,0,0xCC0020)
  remaining=max(.0001,1-motion[6])
  opacity=round(255*min(1,max(0,(phase-motion[6])/remaining)))
  alpha(work,start,0,WIDTH-start,HEIGHT,dc,start,0,WIDTH-start,HEIGHT,D(opacity<<16))
  motion[6]=phase
  g.BitBlt(target,0,0,WIDTH,HEIGHT,work,0,0,0xCC0020)
 elif motion and motion[0]=='toggle' and motion[5]:
  area=switches.get(motion[1])
  if area:
   x,y,val=area
   begin();body(True);origin(0,0)
   try:
    box(x-1,y-1,44,26,CARD,0)
    knob(x,y,motion[1],val)
   finally:body(False);end()
   a=px(x-2);b=px(y-2)
   g.BitBlt(target,a,b,px(46),px(28),dc,a,b,0xCC0020)
  else:clear_motion()
 else:
  draw()
  if motion:motion[5]=True
  g.BitBlt(target,0,0,WIDTH,HEIGHT,dc,0,0,0xCC0020)
 if not motion:wave_start()
switches={}
def knob(x,y,key,value):
 op=('toggle',key)
 t=float(value)
 if motion and motion[:2]==['toggle',key]:t=motion[2]+(float(value)-motion[2])*phase
 c=blend(0x92F7D6 if hover==op else MINT,0x576880 if hover==op else 0x3B485D,round(t*20)/20)
 box(x,y,42,24,c,12)
 box(x+3+18*t,y+3,18,18,blend(BG,WHITE,round(t*20)/20),9)
def switch(x,y,key,value):
 switches[key]=x+OX,y+OY,value
 knob(x,y,key,value)
 hit(x-5,y-6,52,36,('toggle',key))
def track(x,y,w,p,c,h=6):
 box(x,y,w,h,LINE,h/2)
 if p>0:box(x,y,min(w,max(h,w*p)),h,c,h/2)
drawing_all=False
def rail_plan():
 # Positions follow the window height. Low windows get a tighter rail.
 full=RAIL>100;short=LH<690
 top=(72 if short else 132) if full else 68 if LH<690 else 84
 block=(112 if short else 190) if full else 112 if LH<560 else 154
 pitch=min(42,(LH-top-block-14)/9)
 for j,p in enumerate((0,3,4,7,2,1,6,8,5)):NAV[p]=top+j*pitch+(11 if j>6 else 0)
 NAV[9]=NAV[5]
 return full,short,top,block,pitch
def side():
 global drawing_all,tip,logo_at
 drawing_all=True;tip=None;origin(0,0)
 full,short,*_=rail_plan()
 box(0,0,RAIL,LH,SIDE,0);box(RAIL-1,0,1,LH,LINE,0)
 x,y=(23,18 if short else 31) if full else (14,18)
 logo_at=x,y,36,SIDE
 if mark.value:gd.GdipDrawImageRect(graphics,mark,F(x),F(y),F(36),F(36))
 else:box(x,y,36,36,MINT,11)
 if full:txt(69,y+1,NAME,22,WHITE,True,130)
 rail()
 drawing_all=False
def side_button(x,y,w,ic,c,label,op,ink):
 global tip
 panel(x,y,w,38,19 if studio else 10,PANEL if hover==op else CARD,LINE)
 if w>100:glyph(x+11,y+6,ic,c,16);txt(x+40,y+7,label,14,ink,True,w-44)
 else:
  glyph(x+(w-26)/2,y+6,ic,c,16)
  if hover==op:tip=x+w,y+19,label
 hit(x,y,w,38,op)
def rail():
 global tip
 origin(0,0);full,short,top,block,pitch=rail_plan();tall=min(40,pitch-2)
 x,w=(13,179) if full else (8,47)
 box(5,top-3,RAIL-10,9*pitch+16,SIDE,0)
 selected=NAV[page]
 if motion and motion[0]=='page':
  selected=motion[2]+(selected-motion[2])*phase
 box(x,selected,w,tall,ACCENT,tall/2 if studio else 10)
 for i,ic in enumerate((0xE80F,0xE765,0xE71D,0xE839,0xE81C,0xE713,0xE962,0xE9F9,0xE734)):
  y=NAV[i];op=('page',i);on=i==(5 if page==9 else page);c=MINT if on else WHITE if hover==op else DIM
  if hover==op and not on and not motion:box(x,y,w,tall,PANEL,tall/2 if studio else 10)
  glyph(22 if full else 17,y+tall/2-14,ic,c,18)
  if full:txt(59,y+tall/2-12,tabs[i],15,c,True,130)
  elif hover==op and not motion:tip=x+w,y+tall/2,tabs[i]
  hit(x,y,w,tall,op)
 box(24 if full else 14,top+7*pitch+4,157 if full else 36,1,LINE,0)
 if not drawing_all:return
 tone=GOLD if paused else MINT;ic=0xE768 if paused else 0xE769;label='Fortsetzen' if paused else 'Pausieren'
 give=('link','donate_url');op=('link','website')
 if full:
  if short:
   side_button(19,LH-108,80,ic,tone,label,('pause',0),WHITE);side_button(107,LH-108,80,0xEC32,GOLD,'Buy us a coffee',give,GOLD);base_y=LH-60
  else:
   side_button(19,LH-179,168,ic,tone,label,('pause',0),WHITE);side_button(19,LH-135,168,0xEC32,GOLD,'Buy us a coffee',give,GOLD);base_y=LH-77
   box(24,LH-86,157,1,LINE,0)
  if logo.value:gd.GdipDrawImageRect(graphics,logo,F(22),F(base_y+4),F(40),F(41.4))
  txt(73,base_y,'MADE BY',10,FAINT,True,125)
  txt(72,base_y+16,'Synapse Labs',17,MINT if hover==op else WHITE,True,128)
  hit(16,base_y-3,178,50,op)
 else:
  if LH>=560:side_button(10,LH-144,43,0xEC32,GOLD,'Buy us a coffee',give,GOLD)
  side_button(10,LH-100,43,ic,tone,label,('pause',0),WHITE)
  if logo.value:gd.GdipDrawImageRect(graphics,logo,F(16),F(LH-48),F(32),F(33.1))
  if hover==op:tip=55,LH-32,'Made by Synapse Labs'
  hit(8,LH-54,47,46,op)
def graph(y,h):
 panel(0,y,CW,h)
 small=CW<600;top=y+(79 if small else 57);bottom=y+h-36;right=CW-23;left=67
 txt(18,y+17,'Live-Latenz  ·  letzte 2 Minuten',16,WHITE,True,CW-36 if small else CW-340)
 for i,(label,c) in enumerate([('Extern',MINT),('Router',BLUE),('Fehltest',RED)]):
  x=(18 if small else CW-310)+98*i;line=y+(44 if small else 22);box(x,line+8,8,8,c,4);txt(x+14,line,label,13,c,False,80)
 m=max(40,math.ceil(max([v for s in samples for v in s[1:]] or [0])/20)*20);step=(bottom-top)/4
 for i in range(5):
  line=top+step*i;ln([(left,line),(right,line)],LINE,1);txt(8,line-10,str(int(m*(4-i)/4)),12,DIM,False,48,2)
 for ix,c in [(2,BLUE),(1,MINT)]:
  pts=[]
  for s in samples:
   x=round(right-(samples[-1][0]-s[0])*(right-left)/120)
   if x<left:continue
   if s[ix]<0:
    ln(pts,c);pts=[]
    if ix==1:ln([(x,top),(x,bottom)],RED)
   else:pts.append((x,round(bottom-s[ix]*(bottom-top)/m)))
  ln(pts,c)
  if pts:box(pts[-1][0]-4,pts[-1][1]-4,8,8,c,4)
 for x,label,align in [(left,'−2 min',0),((left+right)/2-40,'−1 min',1),(right-80,'Jetzt',2)]:txt(x,bottom+5,label,12,DIM,False,80,align)
chart_mode=0
def chart_values():
 start=start_day(period,date.fromisoformat(current))
 values=[0.0]*24
 for dt,b in days.items():
  if start<=dt<=current:
   for hr,pair in b.get('hourly',{}).items():
    values[int(hr)]+=pair[chart_mode]
 if chart_mode:values=[v*0.0254/settings['dpi'] for v in values]
 return values
def chart_value(v):
 return (dec(f'{v:.2f} m') if chart_mode else num(v)+' Klick'+('s' if v!=1 else ''))
def activity(w,y,h):
 panel(0,y,w,h)
 small=w<420;shift=38 if small else 0
 txt(20,y+13,'Aktivität nach Uhrzeit',17,WHITE,True,w-40 if small else w-210)
 for i,label in enumerate(('Klicks','Strecke')):
  button((20 if small else w-187)+i*86,y+(43 if small else 9),80,label,('chart',i),i==chart_mode)
 values=chart_values();peak=max(values)
 active=hover[1] if hover and hover[0]=='hour' else values.index(peak)
 tone=GOLD if chart_mode else MINT
 txt(20,y+45+shift,(('Spitze    ' if not hover or hover[0]!='hour' else '')+f'{active:02}–{active+1:02} Uhr    ·    '+chart_value(values[active])) if peak else 'Noch keine Messwerte im Zeitraum',13,tone,True,w-40)
 top=y+77+shift;bottom=y+h-46;step=(w-44)/24
 for line in (top,(top+bottom)/2,bottom):box(22,line,w-44,1,LINE,0)
 for hour,v in enumerate(values):
  x=22+hour*step
  height=0 if not v else max(4,round((bottom-top-1)*v/peak))
  if height:box(x+step*.1,bottom-height,step*.74,height,tone if hour==active else blend(tone,CARD,.6),4)
  else:box(x+step*.1,bottom-3,step*.74,3,FAINT if hour==active else LINE,1)
  hit(x,top-4,step,bottom-top+9,('hour',hour))
  if hour%4==0:txt(x+1,bottom+8,f'{hour:02}',12,DIM,False,40)
 txt(w-62,bottom+8,'24',12,DIM,False,40,2)
def click_rows(w,y,h):
 counts=view['clicks'];total=counts.total()
 panel(0,y,w,h)
 txt(20,y+10,'Tasten im Vergleich',16,WHITE,True,w-40)
 at=max(112,w*.28);pitch=(h-43)/5
 for j,label in enumerate(sorted(mouse_names,key=lambda k:-counts[k])):
  line=y+37+j*pitch;v=counts[label];ratio=v/max(1,total);tone=[MINT,BLUE,LILAC,GOLD,RED][j]
  txt(21,line,label,13,DIM,False,at-26)
  track(at,line+9,w-at-166,ratio,tone,5)
  txt(w-158,line,f'{ratio*100:.1f} %',13,DIM,False,64,2)
  txt(w-94,line,num(v),13,WHITE,True,72,2)
def mousepage():
 counts=view['clicks'];total=counts.total()
 header('Maus','Klicks und zurückgelegte Strecke')
 metric(0,'Mausklicks',num(total),'Alle fünf Tasten',MINT)
 metric(1,'Mausstrecke','≈ '+meters(view),'Geschätzt aus Sensordaten' if CW>=880 else 'Schätzwert',GOLD)
 metric(2,'Linksklicks',num(counts['Links']),'Primäre Maustaste',LILAC)
 metric(3,'Rechtsklicks',num(counts['Rechts']),'Sekundäre Maustaste',BLUE)
 y=metrics_end();two=CW>=740
 side_w=max(310,CW*.39) if two else CW;w=CW-side_w-16 if two else CW;x=w+16 if two else 0
 guide='Klicke auf die Zahl und trage die DPI deiner Maus ein. Der Startwert ist 800 DPI. Die Schätzung wird für alle Zeiträume neu berechnet. Bei wechselnden DPI kann die tatsächliche Strecke abweichen.'
 note_text=warning or 'Es werden keine Mauspositionen gespeichert.'
 tall=para(0,0,guide,14,DIM,side_w-44,show=False)+para(0,0,note_text,13,DIM,side_w-44,show=False)+206
 room=BH-y;high=max(367,tall,min(room,560)) if two else 0
 upper=high-143-15 if two else 209 if CW>=420 else 250
 activity(w,y,upper);click_rows(w,y+upper+15,143)
 top=y if two else y+upper+15+143+15
 if not two:high=tall
 panel(x,top,side_w,high);txt(x+22,top+20,'Maus kalibrieren',18,WHITE,True,side_w-44)
 at=x+side_w-169;txt(x+22,top+64,'Empfindlichkeit',15,DIM,False,side_w-200);panel(at,top+57,147,36,9,BG,GOLD if hover==('edit',5) or editing==5 else LINE)
 txt(at+6,top+61,num(limit(5)),18,GOLD,True,85,2);txt(at+102,top+63,'DPI',14,GOLD,False,40)
 edits[5]=at+5+OX,top+60+OY,92,30
 hit(at,top+57,147,36,('edit',5))
 line=top+110+para(x+22,top+110,guide,14,DIM,side_w-44)+16
 box(x+22,line,side_w-44,1,LINE,0)
 txt(x+22,line+16,'Mausstatistik',15,WHITE,True,side_w-110);switch(x+side_w-64,line+16,'mouse',settings['mouse'])
 para(x+22,line+52,note_text,13,RED if warning else DIM,side_w-44)
 return top+high
def netstats():
 kind,desc,speed,*_=link
 header('Netzwerk',desc)
 def average(key,n):return dec(f'{view[key]/view[n]:.1f} ms') if view[n] else '–'
 ok=view['verified']-view['unreachable']
 metric(0,'Latenz Ø',(f'{view["latency_sum"]/ok:.1f} ms' if ok else '–'),num(view['verified'])+' Tests',MINT)
 metric(1,'Router-Ping Ø',average('rsum','rn'),num(view['rn'])+' Antworten',BLUE)
 metric(2,'Paketverlust',percent(view['lost'],view['sent']),f'{num(view["lost"])} von {num(view["sent"])} Tests',LILAC)
 metric(3,'Übertragen',bytestr(view['down']+view['up']),'↓ '+bytestr(view['down'])+'   ↑ '+bytestr(view['up']),GOLD)
 live='Live    '+kind+'   '+rate(speed)+('   ·   '+str(quality)+' % Signal' if quality>=0 else '')
 times=f'LAN   {duration(view["lan"])}      ·      WLAN   {duration(view["wifi"])}'
 detail=f'Live    {method}  {ms(net)}   ·   Router  {ms(router)}   ·   Jitter  {jitter:.1f} ms   ·   Verlust   {loss:.1f} %   ·   ↓  {down:.2f} Mbit/s    ↑  {up:.2f} Mbit/s'
 state=('Pausiert' if paused else status)+'    ·    '+info;side_by=CW>=700
 a=para(0,0,detail,14,DIM,CW-36,show=False);b=para(0,0,state,14,DIM,CW-36,show=False)
 high=42+(0 if side_by else 26)+a+11+b+16
 y=metrics_end();gh=max(237 if CW>=600 else 250,BH-y-16-high)
 graph(y,gh);y+=gh+16
 panel(0,y,CW,high)
 big(18,y+12,times,15,MINT,CW-350 if side_by else CW-36,least=12)
 txt(CW-322 if side_by else 18,y+13 if side_by else y+38,live,14,BLUE,True,304 if side_by else CW-36,2 if side_by else 0)
 line=y+42+(0 if side_by else 26)
 para(18,line,detail,14,WHITE,CW-36);para(18,line+a+11,state,14,DIM,CW-36)
 return y+high
def overview():
 if studio:return dashboard()
 keys=view['keys'];apps=view['apps']
 header('Übersicht','Deine Aktivität seit '+since[8:10]+'.'+since[5:7]+'.'+since[:4])
 for i,row in enumerate((('PC-Wachzeit',duration(view['awake']),'Ohne Standby',MINT),('Tastendrücke',num(keys.total()),f'{len(keys)} verschiedene Tasten',LILAC),
   ('Aktive App-Zeit',duration(sum(apps.values())),f'{len(apps)} Programme',BLUE),('Mausklicks',num(view['clicks'].total()),'Strecke   ≈ '+meters(view),GOLD))):
  x,y,w=metric(i,*row)
  if i:hit(x,y,w,122,('page',(0,1,2,6)[i]))
 y=metrics_end();two=CW>=680;w=(CW-12)/2 if two else CW
 ph=max(262,min(470,BH-y-110)) if two else 262;many=max(3,int((ph-74)/37))
 for idx,counts,label,c in [(0,keys,'Häufigste Tasten',LILAC),(1,apps,'Apps & Spiele',BLUE)]:
  x=idx*(w+12) if two else 0;top=y if two else y+idx*(ph+14);panel(x,top,w,ph)
  op=('page',idx+1)
  txt(x+20,top+15,label,18,WHITE,True,w-170)
  txt(x+w-145,top+19,'Alle anzeigen',13,WHITE if hover==op else c,True,100,2);glyph(x+w-43,top+19,0xE72A,c,13);hit(x+w-145,top+11,132,39,op)
  box(x+20,top+56,w-40,1,LINE,0)
  items=counts.most_common(many);at=w*.43;bars=w>=330
  if not items:para(x+20,top+110,'Noch keine Daten in diesem Zeitraum.',14,DIM,w-40)
  for j,(key,value) in enumerate(items):
   line=top+69+37*j;txt(x+20,line+1,f'{j+1:02}',12,FAINT,True,30)
   if not idx:
    title=keyname(key);kw=min(at-64 if bars else w-200,max(31,len(title)*8+16))
    panel(x+54,line-1,kw,26,6,PANEL,0x39495D);txt(x+54,line,title,14,WHITE,True,kw,1)
   else:txt(x+50,line,key,14,WHITE,True,at-56 if bars else w-190)
   if bars:track(x+at,line+10,w-at-154,value/max(items[0][1],.001),c)
   txt(x+w-150,line,num(value) if not idx else duration(value),14,WHITE,True,130,2)
 y+=(ph if two else 2*ph+14)+16
 tone=GOLD if paused or status not in ('Verbindung stabil','Internet erreichbar') else MINT
 facts=f'{link[0]}    ·    {rate(link[2])}    ·    {method} {ms(net)}    ·    {loss:.1f} % Verlust    ·    {view["episodes"]} Störungen'
 wide=CW>=640;room=CW-77-(200 if wide else 20);a=para(0,0,facts,14,DIM,room,show=False);high=56+a+(0 if wide else 50)
 panel(0,y,CW,high)
 box(20,y+20,42,42,blend(tone,CARD,.11),13)
 glyph(26,y+26,0xE839,tone,20)
 txt(77,y+14,status if not paused else 'Pausiert',17,WHITE,True,room)
 para(77,y+42,facts,14,DIM,room)
 button(CW-182 if wide else 77,y+26 if wide else y+52+a,160,'Netzwerk öffnen',('page',3))
 return y+high
def ranking():
 global offset,rows
 keyview=page==1;counter=view['keys' if keyview else 'apps'];items=counter.most_common();total=counter.total()
 header('Tastatur' if keyview else 'Apps & Spiele',num(total)+' Anschläge' if keyview else duration(total)+' im Vordergrund')
 ph=BH-50;rows=max(3,int((ph-52)/39));share=CW>=600;at=CW*.43;bar_w=CW*.24;name_x=102 if CW>=500 else 66
 panel(0,0,CW,ph)
 for x,label,w,align in [(23,'RANG',60,0),(name_x,'TASTE' if keyview else 'PROGRAMM',150,0)]+([(at,'ANTEIL',100,0)] if share else [])+[(CW-173,'ANZAHL' if keyview else 'AKTIVE ZEIT',150,2)]:txt(x,14,label,12,DIM,True,w,align)
 offset=min(offset,max(0,len(items)-rows));c=LILAC if keyview else BLUE
 if not items:para(23,100,'Noch keine Einträge in diesem Zeitraum.' if settings['keys' if keyview else 'apps'] else 'Ausgeschaltet. Du kannst es in den Einstellungen aktivieren.',16,DIM,CW-46)
 for j,(key,v) in enumerate(items[offset:offset+rows]):
  y=56+j*39;rank=j+offset+1
  box(21,y-8,CW-42,1,LINE,0)
  txt(23,y,'#'+str(rank),14,GOLD if rank<=3 else FAINT,True,60)
  txt(name_x,y,keyname(key) if keyview else key,15,WHITE,True,(at if share else CW-140)-name_x-12)
  if share:
   track(at,y+9,bar_w,v/total,c)
   txt(at+bar_w+14,y,f'{100*v/max(total,0.01):.1f} %',14,DIM,False,70)
  txt(CW-153,y,num(v) if keyview else duration(v),15,WHITE,True,130,2)
 if CW>=640:txt(2,BH-28,'Gedrückthalten zählt einmal.' if keyview else 'Erfasst wird die Zeit im aktiven Fenster.',14,DIM,False,CW-350)
 nav(len(items),BH-34,CW)
 return BH
def nav(count,y,right):
 txt(right-340,y+6,f'{offset+1 if count else 0} – {min(offset+rows,count)} von {count}',14,DIM,False,142,2)
 button(right-184,y,87,'Zurück',('scroll',-rows));button(right-87,y,87,'Weiter',('scroll',rows))
def history():
 global offset,rows
 filtered=[e for e in events if e[0][:10]>=start_day(period,date.fromisoformat(current))]
 header('Verlauf','Netzwerkereignisse und Warnungen')
 one=CW>=580;wide=CW>=600;step=39 if wide else 54;ph=BH-(50 if one else 92);rows=max(2,int((ph-52)/step));at=233 if wide else 130
 panel(0,0,CW,ph);offset=min(offset,max(0,len(filtered)-rows))
 txt(23,14,'ZEITPUNKT',12,DIM,True,100);txt(at,14,'EREIGNIS',12,DIM,True,200)
 if not filtered:para(23,76,'Keine Ereignisse in diesem Zeitraum.',16,DIM,CW-46)
 for i,(t,msg) in enumerate(filtered[offset:offset+rows]):
  y=56+i*step;box(22,y-8,CW-44,1,LINE,0)
  txt(23,y,t if wide else t[5:16],14,DIM,False,at-50);box(at-21,y+8,7,7,MINT if any(t in msg for t in ('wieder','back to normal','restored','available again')) else GOLD,4)
  if wide:txt(at,y,msg,15,WHITE,False,CW-at-18)
  else:para(at,y,msg,14,WHITE,CW-at-14,most=2)
 button(0,ph+16 if one else ph+8,201 if one else CW,'Datenordner öffnen',('folder',0));nav(len(filtered),BH-34,CW)
 return BH
def config():
 header('Einstellungen','Zahl anklicken und mit Enter bestätigen.')
 two=CW>=720;right_w=max(336,CW*.4) if two else CW;w=CW-right_w-16 if two else CW
 hint=warning or 'Paketverlust über 60 Sekunden. Die Wartezeit gilt auch bei Ausfällen.'
 tail=para(0,0,hint,13,DIM,w-42,show=False);need=58+5*85+tail+6
 high=max(need,min(BH,720)) if two else need
 pitch=(high-64-tail)/5
 panel(0,0,w,high)
 txt(22,16,'Warnschwellen',18,WHITE,True,w-44)
 for i in range(5):
  y=56+i*pitch;v=limit(i);c=accents[i]
  txt(22,y+4,labels[i],15,WHITE,True,w-190)
  op=('edit',i);at=w-161
  panel(at,y-2,139,32,8,BG,c if hover==op or editing==i else 0x364459)
  txt(at+10,y+1,str(v),16,c,True,65,2);txt(at+84,y+3,units[i],13,DIM,False,50)
  hit(at,y-2,139,32,op);edits[i]=at+6+OX,y+OY,72,28
  a=31;span=w-62;sliders[i]=a+OX,span;track(a,y+43,span,v/limits[i],c,5)
  cx=a+span*v/limits[i];cy=y+45.5
  if hover==('drag',i) or drag==i:box(cx-14,cy-14,28,28,blend(c,CARD,.23),14)
  box(cx-9,cy-9,18,18,c,9);box(cx-5,cy-5,10,10,BG,5)
  txt(22,y+55,'0 · sofort' if i==3 else '0 · aus',12,DIM,False,120);txt(w-162,y+55,num(limits[i])+' '+units[i],12,DIM,False,140,2)
  hit(a-11,y+31,span+22,26,('drag',i))
 para(21,high-tail-10,hint,13,RED if warning else DIM,w-42)
 x=w+16 if two else 0;top=0 if two else high+16
 test_text=notice or 'Test auch bei einer LAN-Verbindung möglich.'
 lower=151+para(0,0,test_text,13,DIM,right_w-42,show=False);options_=[('games','Spiele-Berichte'),('apps','App-Zeiten'),('keys','Tastendrücke zählen'),('mouse','Maus zählen'),('alerts','Benachrichtigungen')]
 options_.append(('discord','Discord-Status'))
 options_.append(('start','Windows-Autostart'));count=len(options_)+2
 step=max(34,min(42,(high-lower-16-49)/count)) if two else 36;upper=49+count*step
 panel(x,top,right_w,upper)
 txt(x+22,top+16,'Erfassung & System',18,WHITE,True,right_w-44)
 for i,(key,label) in enumerate(options_):
  y=top+50+i*step
  if i:box(x+22,y-5,right_w-44,1,LINE,0)
  val=startup_on() if key=='start' else settings[key]
  txt(x+22,y,label,15,WHITE,False,right_w-(206 if key=='discord' else 110));switch(x+right_w-65,y,key,val)
  if key=='discord':chip(x+right_w-167,y,90,'Anpassen',('page',9))
  hit(x+22,y-4,right_w-44,32,('toggle',key))
 for n,label,options in [(count-2,'Sprache',[('Deutsch',('lang','de'),german),('English',('lang','en'),not german)]),(count-1,'Design',[('Studio',('theme',1),studio),('Klassik',('theme',0),not studio)])]:
  y=top+50+n*step
  box(x+22,y-5,right_w-44,1,LINE,0);txt(x+22,y,label,15,WHITE,False,right_w-240)
  for j,(t,op,on) in enumerate(options):chip(x+right_w-195+j*88,y,84,t,op,on)
 y=top+upper+16;lower=max(lower,high-upper-16) if two else lower
 panel(x,y,right_w,lower)
 glyph(x+19,y+12,0xE7F4,MINT,18);txt(x+55,y+13,'Benachrichtigungen',16,WHITE,True,right_w-70)
 line=y+44+para(x+22,y+44,test_text,13,MINT if notice_ok and notice else DIM if notice_ok else RED,right_w-42)+12
 bw=(right_w-52)/2
 button(x+22,line,bw,'Testmeldung',('test',0))
 button(x+30+bw,line,bw,'Windows-Optionen',('winsettings',0))
 txt(x+22,line+45,'WLAN-Warnungen gelten nur bei WLAN.',13,DIM,False,right_w-40)
 return y+lower if two is False else max(high,y+lower)
def richpage():
 header('Discord-Status','Was andere in deinem Discord-Profil sehen.')
 two=CW>=740;left=min(400,max(330,CW*.42)) if two else CW;right=CW-left-16 if two else CW
 live=settings['discord'] and bool(brand.get('discord_id'))
 panel(0,0,left,62);txt(22,11,'Im Profil zeigen',16,WHITE,True,left-200);txt(22,33,rich_state(),13,MINT if live and rich.connected else DIM,False,left-200)
 switch(left-65,19,'discord',settings['discord']);hit(16,6,left-180,50,('toggle','discord'));chip(left-163,19,84,'Zurück',('page',5))
 # The preview is built from the same card that is sent.
 card=rich_card();top=78;button_=card.get('buttons');tall=176+(44 if button_ else 0)
 panel(0,top,left,tall);txt(22,top+14,'Vorschau',16,WHITE,True,left-44)
 at=top+50;gd.GdipDrawImageRect(graphics,mark,F(OX+22),F(OY+at),F(76),F(76)) if mark.value else box(22,at,76,76,MINT,17)
 mood=card['assets']['small_image'];box(79,at+57,24,24,CARD,12);box(82,at+60,18,18,{'good':MINT,'warn':GOLD}.get(mood,DIM),9)
 room=left-136;line=at+2;txt(114,line,NAME,15,WHITE,True,room);line+=23
 for key in ('details','state'):
  if key in card:big(114,line,card[key],13,DIM,room,False,9);line+=20
 if 'timestamps' in card:
  gone=max(0,int(time.time())-card['timestamps']['start']);glyph(108,line,0xE823,MINT,12);txt(134,line,(f'{gone//3600}:' if gone>=3600 else '')+f'{gone//60%60:02}:{gone%60:02}',13,MINT,False,room-20)
 txt(22,at+90,'Schaltet alle 15 Sekunden um, wenn nicht alles passt.' if max(len(rich_groups(n,rich_values())) for n in (1,2))>1 else '',12,FAINT,False,left-44)
 if button_:panel(22,top+tall-56,left-44,36,9,PANEL,LINE);txt(22,top+tall-49,button_[0]['label'],14,WHITE,True,left-44,1)
 low=top+tall+16;panel(0,low,left,162);txt(22,low+14,'Statistiken zeigen für',15,WHITE,True,left-44)
 w=(left-44-18)/4.5
 for i,t in enumerate(('Heute','Woche','Monat','Insgesamt')):chip(22+i*(w+6),low+42,w*1.5 if i==3 else w,t,('richperiod',i),rich_period()==i)
 for i,(key,label) in enumerate((('rich_timer','Laufzeit anzeigen'),('rich_button','Knopf zu unserer Webseite'))):
  y=low+84+i*36;box(22,y-5,left-44,1,LINE,0);txt(22,y,label,14,WHITE,False,left-110);switch(left-65,y,key,settings[key]);hit(22,y-4,left-44,32,('toggle',key))
 low+=162
 # One row per value: hidden, first or second line
 x=left+16 if two else 0;y0=0 if two else low+16;values=rich_values();count=len(RICH)
 note_='Das Dreieck heißt: Dafür ist die Erfassung in den Einstellungen aus. IP-Adresse, Anbieter und Gerätenamen werden nie gesendet.';size=para(0,0,note_,13,DIM,right-8,show=False)
 step=max(35,min(44,(max(low,BH)-74-size)/count)) if two else 37;high=58+count*step
 panel(x,y0,right,high);txt(x+22,y0+14,'Was wird angezeigt?',16,WHITE,True,right-44)
 w=min(72,(right-44-126)/3)
 for i,(key,label,_) in enumerate(RICH):
  y=y0+50+i*step;place=rich_place(key);at=x+right-22-3*w-8
  if i:box(x+22,y-(step-25)/2,right-44,1,LINE,0)
  off=key in ('keys','topkey') and not settings['keys'] or key in ('clicks','travel') and not settings['mouse'] or key=='topapp' and not settings['apps'] or key in ('game','spikes') and not settings['games']
  big(x+22,y+1,label,14,WHITE if place and key in values else DIM,at-x-32-(22 if off else 0),False,10)
  if off:glyph(at-34,y-1,0xE7BA,GOLD if place else FAINT,13)
  for j,t in enumerate(('Aus','Zeile 1','Zeile 2')):chip(at+j*(w+4),y,w,t,('rich',(key,j)),place==j)
 hint=y0+high+12;para(x+4,hint,note_,13,DIM,right-8)
 return max(low,hint+size+4)
report_state='';report_ok=True
def report_worker(first,last,de):
 import report
 try:
  path=C.create_unicode_buffer(260);sh.SHGetFolderPathW(None,5,None,0,path)
  folder=data if test else Path(path.value or Path.home())/NAME
  folder.mkdir(parents=True,exist_ok=True)
  target=folder/(NAME+'-'+('Bericht' if de else 'Report')+'-'+time.strftime('%Y-%m-%d-%H%M%S')+'.pdf')
  code=0 if report.build(data,first,last,target,de,brand) else 1
  if not code and not test:os.startfile(target)
 except Exception:log();code=2
 if not test:u.PostMessageW(P(hwnd),0x8104,code,0)
 return code
def report_done(code):
 global report_state,report_ok
 report_ok=code==0
 report_state=('PDF liegt unter Dokumente.','Keine Messwerte im Zeitraum.','PDF konnte nicht erstellt werden.')[code];refresh()
def day_label(s):return s[8:10]+'.'+s[5:7]+'.' if german else s[5:10]
def reports():
 global offset,rows
 header('Berichte','Nachweis für den Anbieter und Spielrunden')
 two=CW>=700;w=(CW-12)/2 if two else CW;tight=w<440;high=314 if tight else 300
 panel(0,0,w,high);txt(20,14,'Provider-Bericht',18,WHITE,True,w-40)
 txt(20,42,'Ausfälle, Ping und Verlust als PDF für den Support.',13,DIM,False,w-30)
 ok=view['verified']-view['unreachable']
 for i,(label,v) in enumerate([('Erreichbarkeit',percent(ok,view['verified'])),('Störungen',num(view['episodes'])),('Paketverlust',percent(view['lost'],view['sent'])),('Latenz im Schnitt',dec(f"{view['latency_sum']/ok:.1f} ms") if ok else '–')]):
  y=76+i*38;box(20,y-5,w-40,1,LINE,0);txt(20,y+3,label,15,DIM,False,w-160);txt(w-140,y+1,v,17,WHITE,True,120,2)
 button(20,240,200,'PDF erstellen' if pro else 'PDF erstellen  ·  Pro',('report',0) if pro else ('page',8),True)
 txt(20 if tight else 234,281 if tight else 247,report_state,13,MINT if report_ok else RED,False,w-40 if tight else w-250)
 # Average latency per day
 x0=w+12 if two else 0;y0=0 if two else high+14;key_w=textw('Rot: Tag mit Störung',12)+4
 panel(x0,y0,w,high);txt(x0+20,y0+14,'Latenz pro Tag',18,WHITE,True,w-50-key_w);txt(x0+w-20-key_w,y0+18,'Rot: Tag mit Störung',12,DIM,False,key_w,2)
 limit_days=365 if pro else 14
 first=(date.fromisoformat(current)-timedelta(days=limit_days)).isoformat()
 found=[(d,b['latency_sum']/max(1,b['verified']-b['unreachable']),b.get('episodes',0)) for d,b in sorted(days.items()) if d>first and b.get('verified',0)>b.get('unreachable',0)]
 most=60 if w>=400 else 40
 if not found:para(x0+20,y0+136,'Noch keine Daten in diesem Zeitraum.',14,DIM,w-40)
 elif len(found)>most:
  step=math.ceil(len(found)/most)
  found=[(p[0][0],sum(v for _,v,_ in p)/len(p),sum(e for *_,e in p)) for p in (found[i:i+step] for i in range(0,len(found),step))]
 if found:
  peak=max(20,max(v for _,v,_ in found));bw=min(54,(w-40)/max(len(found),8));ground=y0+high-36
  for i,(d,v,bad) in enumerate(found):
   h=max(4,(high-115)*v/peak);x=x0+20+i*bw
   box(x,ground-h,max(2,bw-5 if bw>10 else bw-1.5),h,RED if bad else BLUE,4)
   if bw>=28:txt(x,ground-h-21,f'{v:.0f}',12,DIM,False,bw-5,1)
  box(x0+20,ground+1,w-40,1,LINE,0)
  txt(x0+20,ground+6,day_label(found[0][0]),12,DIM,False,70)
  if len(found)>3:txt(x0+20+(len(found)-1)*bw-30,ground+6,day_label(found[-1][0]),12,DIM,False,70,1)
 # Game sessions
 top=y0+high+16;note_text='Gemessen wird der Weg ins Internet, nicht der Spielserver.';wide=CW>=640
 shift=0 if wide else para(0,0,note_text,12,DIM,CW-40,show=False)+4
 found=tracker.sessions if pro else tracker.sessions[:1];avail=BH-top
 rows=max(4,int((avail-68-shift-(46 if len(tracker.sessions)>4 else 0))/31));foot=len(found)>rows or not pro and len(tracker.sessions)>1
 tall=max(194,avail,70+shift+(min(len(found),rows) if found else 2)*31+(46 if foot else 0))
 panel(0,top,CW,tall);txt(20,top+12,'Spielrunden',17,WHITE,True,CW-40 if not wide else 180)
 if wide:txt(210,top+15,note_text,12,DIM,False,CW-230,2)
 else:para(20,top+37,note_text,12,DIM,CW-40)
 fields=[f for f in (('SPIEL',2.1,0),('START',1.25,540),('DAUER',1.25,740),('PING Ø',.85,0),('SPITZEN',.95,640),('VERLUST',1,440),('VERMUTLICH',2.2,0)) if CW>=f[2]]
 unit=(CW-40)/sum(f[1] for f in fields)
 offset=min(offset,max(0,len(found)-rows));shown=found[offset:offset+rows]
 x=20
 for label,weight,_ in fields:
  txt(x,top+42+shift,label,12,DIM,True,unit*weight-6)
  for j,e in enumerate(shown):
   why=games.cause(e)
   v={'SPIEL':e['game'],'START':day_label(e['start'])+' '+e['start'][11:16],'DAUER':duration(e['seconds']),'PING Ø':f"{e['sum']/max(1,e['n']):.0f} ms",'SPITZEN':str(e['spikes']),'VERLUST':percent(e['lost'],e['sent'],1),'VERMUTLICH':why}[label]
   txt(x,top+68+shift+j*31,v,14,WHITE if label=='SPIEL' else (MINT if why=='Alles ruhig' else GOLD) if label=='VERMUTLICH' else DIM,label=='SPIEL',unit*weight-6)
  x+=unit*weight
 for j in range(len(shown)):box(20,top+64+shift+j*31,CW-40,1,LINE,0)
 if not found:para(20,top+84+shift,'Spiel mindestens drei Minuten, dann steht es hier.' if settings['games'] else 'Ausgeschaltet. Du kannst es in den Einstellungen aktivieren.',14,DIM,CW-40)
 if not pro and len(tracker.sessions)>1:button(20,top+tall-48,min(300,CW-40),'Alle Runden ansehen mit Pro',('page',8))
 elif len(found)>rows:nav(len(found),top+tall-46,CW-12)
 return top+tall
licence_note='';licence_ok=True
def paste_licence():
 global licence,pro,licence_note,licence_ok
 text=''
 u.GetClipboardData.restype=P;k.GlobalLock.restype=P;k.GlobalLock.argtypes=[P];k.GlobalUnlock.argtypes=[P]
 if u.OpenClipboard(P(hwnd)):
  try:
   handle=u.GetClipboardData(13);ptr=handle and k.GlobalLock(handle)
   if ptr:text=C.wstring_at(ptr)[:400];k.GlobalUnlock(handle)
  finally:u.CloseClipboard()
 use_licence(text)
def use_licence(text):
 global licence,pro,licence_note,licence_ok
 try:found=licensing.check(text,brand['public_key'])
 except ValueError:licence_ok=False;licence_note='In der Zwischenablage ist kein gültiger Schlüssel.';return
 if not licensing.active(found):licence_ok=False;licence_note='Dieser Schlüssel ist abgelaufen.';return
 licence=found;pro=True;licence_ok=True;licence_note='Pro ist aktiv. Danke!'
 licfile.write_text(text.strip(),encoding='utf8');settings['had_pro']=True;save(cfg,settings)
def propage():
 header('Pro','Mehr Verlauf, mehr Nachweise')
 two=CW>=660;w=(CW-12)/2 if two else CW;row=w>=430
 note_text=licence_note or ('' if pro else 'Pro ist abgelaufen. Deine Daten bleiben erhalten.' if settings.get('had_pro') else 'Schlüssel kopieren, dann hier klicken.')
 high=336 if row or pro else 380
 if two:high=max(high,min(400,BH-146))
 for i,(title,items,c) in enumerate([('Kostenlos',['Überwachung und Warnungen','Alle Statistiken','14 Tage Messwerte','Letzte Spielrunde','Keine Werbung'],BLUE),
   ('Pro',['Alles aus der kostenlosen Version','Provider-Bericht als PDF','12 Monate Messwerte','Alle Spielrunden','Unterstützt ein kleines Studio'],MINT)]):
  x=i*(w+12) if two else 0;top=0 if two else i*(258+14);panel(x,top,w,high if two or i else 258,18,None,c if i else LINE)
  txt(x+24,top+18,title,24,c,True,w-48)
  for j,t in enumerate(items):y=top+68+j*37;glyph(x+20,y,0xE73E,c,14);txt(x+54,y,t,15,WHITE,False,w-64)
 base_y=top+high-74-(0 if row or pro else 44)
 if pro:
  text='Dauerhaft freigeschaltet' if licence['expires'] is None else 'Gültig bis '+(licence['expires'].strftime('%d.%m.%Y') if german else licence['expires'].isoformat())
  txt(x+24,base_y+4,text,15,MINT,True,w-48)
 else:
  bw=min(190,(w-60)/2) if row else w-48
  if brand['buy_url']:button(x+24,base_y,bw,'Pro holen',('link','buy_url'),True)
  else:txt(x+24,base_y+5,'Der Verkauf startet bald.',14,DIM,False,bw)
  button(x+w-24-bw if row else x+24,base_y if row else base_y+44,bw,'Schlüssel einfügen',('license',0))
 txt(x+24,top+high-32,note_text,13,DIM if licence_ok else RED,False,w-40)
 top+=high+16;wide=CW>=640;room=CW-(330 if wide else 104);title='Gefällt dir die App? Eine kleine Spende hilft uns.';size=18 if CW>=500 else 16
 a=para(0,0,title,size,WHITE,room,True,show=False);tall=max(110,78+a) if wide else a+138
 panel(0,top,CW,tall,18);glyph(22,top+(tall/2-20 if wide else 18),0xEC32,GOLD,30)
 line=top+(tall-a-28)/2 if wide else top+18
 para(80,line,title,size,WHITE,room,True);txt(80,line+a+6,'Spenden schalten kein Pro frei.',14,DIM,False,room)
 op=('link','donate_url');bx,by,bw=(CW-224,top+(tall-44)/2,200) if wide else (24,top+tall-62,CW-48)
 box(bx,by,bw,44,GOLD if hover!=op else blend(GOLD,WHITE,.8),14);txt(bx,by+10,'Buy us a coffee',15,BG,True,bw,1);hit(bx,by,bw,44,op)
 shown=[(t,key) for t,key in (('Datenschutz','privacy_url'),('Impressum','imprint_url')) if brand[key]]
 for i,(t,key) in enumerate(shown):button(i*150,top+tall+12,140,t,('link',key))
 return top+tall+(46 if shown else 0)
def setup_page():
 global logo_at
 body(True)
 small=CW<600;pad=30 if not small else 18;w=CW-2*pad
 rows_=[('games','Spiele-Berichte','Zeigt nach dem Spielen Ping, Spitzen und die vermutliche Ursache.'),('apps','App-Zeiten','Zählt, wie lange welches Programm im Vordergrund ist.'),
   ('keys','Tastendrücke zählen','Zählt, wie oft jede Taste gedrückt wird. Reihenfolge und Text werden nie erfasst.'),('mouse','Maus zählen','Zählt Klicks und schätzt die Strecke. Positionen werden nie gespeichert.'),
   ('start','Windows-Autostart','Startet im Hintergrund neben der Uhr.')]
 intro=('Prüft alle zwei Sekunden, ob deine Verbindung sauber läuft.','Alle Daten bleiben auf deinem PC. Was zusätzlich erfasst wird, entscheidest du:')
 lan=f'LAN erkannt: {rate(link[2])}. Fällt der Wert, bekommst du eine Warnung.' if link[0]=='LAN' and link[2]>0 else ''
 last=warning or 'Alles lässt sich später in den Einstellungen ändern.'
 tall=lambda text,size,width:para(0,0,text,size,DIM,width,show=False)
 sizes=[max(62,25+tall(t,13,w-80)+20) for *_,t in rows_]
 head=96 if not small else 134;a=tall(intro[0],15,w);b=tall(intro[1],14,w);c=tall(lan,14,w)+6 if lan else 0;e=tall(last,13,w)
 high=head+a+6+b+12+sum(sizes)+16+c+e+18+44+26
 y=max(14,(BH-high)/2);start=y
 panel(0,y,CW,high,22)
 if mark.value:gd.GdipDrawImageRect(graphics,mark,F(OX+pad),F(OY+y+26),F(56),F(56))
 logo_at=OX+pad,OY+y+26,56,CARD
 at=pad+72 if not small else pad+68
 big(at,y+26,'Willkommen bei '+NAME,28,WHITE,CW-at-(190 if not small else pad));txt(at+1,y+63,'Made by Synapse Labs',13,FAINT,True,CW-at-pad)
 bx,by=(CW-pad-152,y+34) if not small else (pad,y+96)
 chip(bx,by,74,'Deutsch',('lang','de'),german);chip(bx+78,by,74,'English',('lang','en'),not german)
 y+=head;y+=para(pad,y,intro[0],15,WHITE,w)+6;y+=para(pad,y,intro[1],14,DIM,w)+12
 for (key,label,text),size in zip(rows_,sizes):
  box(pad,y,w,1,LINE,0)
  txt(pad,y+8,label,16,WHITE,True,w-70);para(pad,y+33,text,13,DIM,w-80)
  switch(CW-pad-42,y+size/2-12,key,startup_on() if key=='start' else settings[key]);hit(pad,y+2,w,size-3,('toggle',key))
  y+=size
 box(pad,y,w,1,LINE,0);y+=14
 if lan:para(pad,y,lan,14,MINT,w);y+=c
 para(pad,y,last,13,RED if warning else DIM,w);y+=e+18
 op=('ready',0);bw=200 if not small else w;bx=(CW-bw)/2;box(bx,y,bw,44,MINT if hover!=op else blend(MINT,WHITE,.8),14);txt(bx,y+9,'Loslegen',16,BG,True,bw,1);hit(bx,y,bw,44,op)
 return start+high+14
def footer():
 y=LH-41
 if messages and not paused:
  box(0,y-6,CW,38,blend(GOLD,CARD,.13),10)
  wide=CW>=560;txt(15,y,('Warnung    ·    ' if wide else '')+next(iter(messages.values())),14 if wide else 13,GOLD,True,CW-165 if wide else CW-56)
  if wide:txt(CW-143,y,'Verlauf öffnen',14,WHITE,True,128,2)
  else:glyph(CW-38,y,0xE72A,WHITE,14)
  hit(0,y-6,CW,38,('page',4));return
 box(1,y+8,8,8,GOLD if paused else MINT,4)
 wide=CW>=820;mid=CW>=520
 txt(19,y,'Pausiert' if paused else 'Aktiv' if not mid else 'Aktiv     ·     Tasten '+('an' if settings['keys'] else 'aus')+'     ·     Maus '+('an' if settings['mouse'] else 'aus')+'     ·     Apps '+('an' if settings['apps'] else 'aus'),13,DIM,False,330 if mid else 80)
 if update_info:txt(CW-240,y,'Version '+update_info[0]+' ist verfügbar',13,MINT,True,238,2);hit(CW-240,y-6,240,30,('update',0))
 elif wide:txt(CW-443,y,'Wach seit Systemstart   '+duration(awake())+'    ·    '+NAME+' '+brand['version']+'    /    '+when,13,DIM,False,441,2)
 elif RAIL<100:txt(CW-200,y,'Made by Synapse Labs',13,DIM,False,198,2)
def scrollbar():
 global bar
 bar=None
 if scroll_max<=0:return
 size=max(36,BH*BH/(BH+scroll_max));at=HEAD+(BH-size)*scroll/scroll_max;bar=at,size
 origin(0,0);box(LW-9,at+2,5,size-4,DIM if hover==('bar',0) or drag=='bar' else 0x465353 if studio else 0x3B485D,2.5);hit(LW-13,HEAD,13,BH,('bar',0))
def bubble():
 if not tip or motion:return
 origin(0,0);x,y,label=tip;w=textw(label,14,True)+24
 panel(x+10,y-16,w,32,9,PANEL,LINE);txt(x+22,y-11,label,14,WHITE,True,w-22)
def draw():
 global view,scroll,scroll_max
 view=aggregate(period)
 for attempt in (0,1):
  arrange();hits.clear();switches.clear();sliders.clear();edits.clear();begin()
  if trace is not None:trace.clear()
  try:
   gd.GdipGraphicsClear(graphics,D(0xff000000|BG))
   if settings['ready']:
    side();origin(LEFT,0);footer()
    height=(overview,ranking,ranking,netstats,history,config,mousepage,reports,propage,richpage)[page]()
   else:height=setup_page()
   body(False)
   scroll_max=max(0.,height-BH) if height-BH>=1 else 0.
   if scroll<=scroll_max:
    scrollbar();bubble();break
   # The content became shorter, for example after resizing.
   scroll=scroll_max
  finally:body(False);end()
import winreg as reg
RUN=r'Software\Microsoft\Windows\CurrentVersion\Run'
APPROVED=r'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
fake_startup=False
def startup_on():
 if test:return fake_startup
 if packaged:return settings.get('start_hint',False)
 try:
  with reg.OpenKey(reg.HKEY_CURRENT_USER,RUN) as key:reg.QueryValueEx(key,NAME)
 except OSError:return False
 try:
  # Windows keeps its own switch in Task Manager. An odd first byte means disabled.
  with reg.OpenKey(reg.HKEY_CURRENT_USER,APPROVED) as key:return not reg.QueryValueEx(key,NAME)[0][0]&1
 except OSError:return True
def set_startup(on):
 global fake_startup
 if test:fake_startup=on;return
 if packaged:os.startfile('ms-settings:startupapps');return
 with reg.CreateKey(reg.HKEY_CURRENT_USER,RUN) as key:
  if on:reg.SetValueEx(key,NAME,0,reg.REG_SZ,f'"{sys.executable}" "{Path(__file__).resolve()}" --tray')
  else:
   try:reg.DeleteValue(key,NAME)
   except FileNotFoundError:pass
 if on:
  try:
   with reg.OpenKey(reg.HKEY_CURRENT_USER,APPROVED,0,reg.KEY_SET_VALUE) as key:reg.DeleteValue(key,NAME)
  except OSError:pass
def visible():return u.IsWindowVisible(P(hwnd)) and not u.IsIconic(P(hwnd))
def refresh():
 if visible():u.InvalidateRect(P(hwnd),None,False)
def show(intro=True):
 if not intro:splash_stop()
 elif not u.IsWindowVisible(P(hwnd)):splash_start()
 u.ShowWindow(P(hwnd),9 if u.IsIconic(P(hwnd)) else 3 if settings.get('maximized') and not u.IsWindowVisible(P(hwnd)) else 5);u.SetForegroundWindow(P(hwnd));refresh()
def pause():
 global paused,job,last_tick,last_bytes,offline,fail_streak
 tick_time();paused=not paused;job=None;last_bytes=None;offline=False
 samples.clear();probes.clear();fail_streak=0;first.clear();sent.clear();messages.clear();last_notice.clear();sync_device();persist()
 event('Pausiert' if paused else 'Fortgesetzt');tray();refresh()
def finish(commit=True):
 global editing,warning
 if editing is None:return
 i=editing;editing=None
 if commit:
  value=C.create_unicode_buffer(40);u.GetWindowTextW(P(edit),value,40)
  v=value.value.strip()
  if v.isdecimal() and (1 if i==5 else 0)<=int(v)<=limits[i]:
   set_limit(i,int(v));save(cfg,settings);warning=''
  elif i==5:warning='Erlaubt sind 1 bis 100.000 DPI.'
  else:warning=f'Bitte eine ganze Zahl von 0 bis {limits[i]} eingeben.'
 u.ShowWindow(P(edit),0);u.SetFocus(P(hwnd));refresh()
def slide(x):
 global staged
 if drag=='bar':
  global scroll
  if bar and BH>bar[1]:scroll=max(0.,min(scroll_max,(mouse[1]-grab-HEAD)*scroll_max/(BH-bar[1])))
  refresh();return
 start,span=sliders[drag]
 staged=round(max(0,min(1,(x-start)/span))*limits[drag]);refresh()
grab=0.
def wheel(n):
 "Scrolls the page, or the list on pages that always fit. Positive is down."
 global scroll,offset,wheel_rest,hover
 finish();hover=None
 if scroll_max>0:scroll=max(0.,min(scroll_max,scroll+n*72))
 elif page in (1,2,4,7) and settings['ready']:
  wheel_rest+=n*(1 if page==7 else 3);step=int(wheel_rest);wheel_rest-=step;offset=max(0,offset+step)
 refresh()
def drop():
 # Warnings use the new value only after the mouse button is released.
 global drag,staged
 if drag not in (None,'bar') and staged is not None:set_limit(drag,staged);save(cfg,settings)
 drag=None;staged=None
def action(code,i,x):
 global scroll,grab,drag,page,offset,editing,warning,period,studio,chart_mode,report_state,report_ok
 finish()
 previous=None
 if code=='page' and page!=i:animate('page',i,NAV[page])
 elif code=='theme' and studio!=bool(i):
  animate('theme',0,0)
  studio=bool(i);settings['studio']=studio;save(cfg,settings);palette()
 elif code=='toggle':
  previous=float(startup_on() if i=='start' else settings[i])
  if motion and motion[:2]==['toggle',i]:previous=motion[2]+(previous-motion[2])*phase
  animate('toggle',i,previous)
 elif code=='period' and period!=i:animate('theme',0,0)
 else:clear_motion()
 if code=='page':page=i;offset=0;scroll=0.;warning=''
 if code=='period':
  period=i;settings['period']=i;offset=0;save(cfg,settings)
 if code=='chart':chart_mode=i
 if code=='rich':settings['rich']={**{k:rich_place(k) for k,_,_ in RICH},i[0]:i[1]};save(cfg,settings);rich_soon()
 if code=='richperiod':settings['rich_period']=i;save(cfg,settings);rich_soon()
 if code=='lang':settings['lang']=i;set_language();save(cfg,settings);tray()
 if code=='link':
  target=brand.get(i) or brand['website']
  if target.startswith('https://') and not test:os.startfile(target)
 if code=='update' and update_info:os.startfile(update_info[1])
 if code=='license':paste_licence()
 if code=='report' and pro and report_state!='PDF wird erstellt …':
  report_state='PDF wird erstellt …';report_ok=True
  pool.submit(report_worker,start_day(period,date.fromisoformat(current)),current,german)
 if code=='ready':
  settings['ready']=True;warning='';scroll=0.
  # A drop below the speed that was negotiated now is worth a warning.
  if link[0]=='LAN' and not settings['limits'][0]:settings['limits'][0]=min(link[2],limits[0])
  save(cfg,settings)
 if code=='scroll':offset=max(0,offset+i)
 if code=='pause':pause()
 if code=='winsettings':os.startfile('ms-settings:notifications')
 if code=='folder':os.startfile(data)
 if code=='test' and notice!='Wird gesendet …':notify('Testmeldung','Hier erscheinen deine Netzwerkwarnungen.')
 if code=='bar' and bar:
  grab=mouse[1]-bar[0] if bar[0]<=mouse[1]<=bar[0]+bar[1] else bar[1]/2
  drag='bar';slide(x)
  if not test:u.SetCapture(P(hwnd))
 if code=='drag':
  drag=i;slide(x)
  if not test:u.SetCapture(P(hwnd))
 if code=='edit':
  editing=i;warning=''
  a,b,c,d=edits[i];low=HEAD+2;high=LH-FOOT-d-2
  if not low<=b<=high:
   # Bring a partly hidden field into view first.
   scroll=max(0.,min(scroll_max,scroll+(b-low if b<low else b-high)));draw();a,b,c,d=edits[i]
  u.MoveWindow(P(edit),px(a),px(b),px(c),px(d),True)
  u.SetWindowTextW(P(edit),str(limit(i)));u.ShowWindow(P(edit),5);u.SetFocus(P(edit));u.SendMessageW(P(edit),177,0,-1)
 if code=='toggle':
  if i=='start':
   try:set_startup(not startup_on())
   except OSError:log();warning='Autostart ließ sich nicht ändern.'
  else:
   settings[i]=not settings[i];sync_device();save(cfg,settings);tray()
   if i=='alerts':last_notice.clear()
   if i in ('discord','rich_timer','rich_button'):rich_soon()
 refresh()
def popup():
 menu=P(u.CreatePopupMenu())
 for i,t in enumerate(['Öffnen','Fortsetzen' if paused else 'Pausieren','Einstellungen','Beenden']+([] if packaged or not (root/'Uninstall.ps1').exists() else ['Deinstallieren …']),1):u.AppendMenuW(menu,0,i,T(t))
 pt=W.POINT();u.GetCursorPos(ref(pt));u.SetForegroundWindow(P(hwnd))
 cmd=u.TrackPopupMenu(menu,0x102,pt.x,pt.y,0,P(hwnd),None)
 u.DestroyMenu(menu)
 if cmd==1:show()
 if cmd==2:pause()
 if cmd==3:show(False);action('page',5,0)
 if cmd==4:remember_size();u.DestroyWindow(P(hwnd))
 if cmd==5 and u.MessageBoxW(P(hwnd),T(NAME+' entfernen? Messdaten und Statistiken bleiben erhalten.'),NAME,0x24)==6:
  import subprocess
  shell=os.path.join(os.environ['SystemRoot'],r'System32\WindowsPowerShell\v1.0\powershell.exe')
  subprocess.Popen([shell,'-NoProfile','-ExecutionPolicy','Bypass','-File',str(root/'Uninstall.ps1')],creationflags=0x08000000,cwd=os.environ['SystemRoot'])
  u.DestroyWindow(P(hwnd))
def release():
 global dc,bmp
 clear_motion();wave_stop();drop_backdrop();splash_release()
 if dc:
  g.DeleteDC(dc);g.DeleteObject(P(bmp));dc=None;bmp=None
def layout(w,h):
 global WIDTH,HEIGHT,scale
 if w<=0 or h<=0:return
 if editing is not None:finish()
 release()
 # Text keeps its size. Only very large windows enlarge everything a little.
 new=DPI_SCALE*max(1,min(2.2,w/DPI_SCALE/1500,h/DPI_SCALE/860));new=round(new*20)/20
 if new!=scale:
  for obj in fonts.values():g.DeleteObject(P(obj))
  fonts.clear();scale=new
 WIDTH=w;HEIGHT=h
 if edit:u.SendMessageW(edit,48,font(18,True),1)
 u.InvalidateRect(P(hwnd),None,False)
def remember_size():
 if not hwnd or u.IsIconic(P(hwnd)) or test:return
 settings['maximized']=bool(u.IsZoomed(P(hwnd)))
 if not settings['maximized']:
  r=W.RECT();u.GetClientRect(P(hwnd),ref(r))
  if r.right>0 and r.bottom>0:settings['window']=[r.right,r.bottom]
 save(cfg,settings)
def paint(h):
 global dc,bmp
 ps=buf(128);target=P(u.BeginPaint(P(h),ps))
 try:
  if not dc:
   dc=P(g.CreateCompatibleDC(target));bmp=image_buffer(target)
   g.SelectObject(dc,P(bmp));g.SelectObject(dc,P(g.GetStockObject(18)));g.SelectObject(dc,P(g.GetStockObject(8)));g.SetBkMode(dc,1)
  frame(target)
 finally:u.EndPaint(P(h),ps)
dc=bmp=hwnd=edit=None
taskbar=u.RegisterWindowMessageW('TaskbarCreated')
CALL=C.WINFUNCTYPE(L,P,I,U,L)
@CALL
def proc(h,msg,w,l):
 global mouse,drag,locked,offset,job,next_ping,last_bytes,hover,settling,fail_streak
 try:
  if msg==0xff:
   count_input(l)
   if w:return 0
  if msg==15 and hwnd:paint(h);return 0
  if msg==20:return 1
  if msg==0x133:
   g.SetTextColor(P(w),color(WHITE));g.SetBkColor(P(w),color(BG));g.SetDCBrushColor(P(w),color(BG));return g.GetStockObject(18)
  if msg==275:
   if w==3:
    if motion and visible():
     if motion[0]=='toggle' and motion[5] and motion[1] in switches:
      x,y,_=switches[motion[1]]
      r=W.RECT(px(x-2),px(y-2),px(x+44),px(y+26))
      u.InvalidateRect(P(hwnd),ref(r),False)
     else:refresh()
    else:clear_motion()
   elif w==1:tick()
   elif w==4:wave_frame()
   elif w==5:
    if visible():refresh()
    else:splash_stop()
   elif w==2:
    u.KillTimer(P(h),2)
    if job and job.done():collect()
   return 0
  if msg==0x8103:toast_result(w,l);return 0
  if msg==0x8104:report_done(w);return 0
  if msg==0x8101:show();return 0
  if msg==0x8102 and not test:u.DestroyWindow(P(h));return 0
  if msg==taskbar and hwnd:tray();return 0
  if msg==0x8100:
   if l==0x202:show()
   elif l==0x205:popup()
   elif l==0x405:show(False);action('page',4,0)
   return 0
  if msg==0x2b1 and w in (7,8):
   locked=w==7;sync_device();persist();return 0
  if msg==0x218:
   if w==4:persist()
   if w in (7,18):job=None;next_ping=0;last_bytes=None;samples.clear();probes.clear();first.clear();pressed.clear();settling=awake()+SETTLE;fail_streak=0
  if splash and msg in (0x201,0x100,0x20a):splash_stop();return 0
  if msg==0x201:
   x=(l&65535)/scale;y=(l>>16)/scale;mouse=x,y;finish()
   for a,b,c,d,op in hits:
    if a<=x<c and b<=y<d:action(*op,x);break
   return 0
  if msg==0x200:
   x=C.c_short(l&65535).value/scale;y=C.c_short(l>>16).value/scale;mouse=x,y
   if drag is not None:slide(x)
   else:
    op=next((v for a,b,c,d,v in hits if a<=x<c and b<=y<d),None)
    if op and op[0] not in ('hour','bar'):u.SetCursor(P(hand))
    if op!=hover:
     hover=op;refresh()
     tracking=(U*3)(24|(2<<32),h,0)
     u.TrackMouseEvent(ref(tracking))
   return 0
  if msg==0x2a3:
   hover=None;refresh()
   return 0
  if msg in (0x202,0x215) and drag is not None:
   drop();u.ReleaseCapture();refresh();return 0
  if msg==0x20a:
   if drag is None:wheel(-C.c_short(w>>16).value/120)
   return 0
  if msg==0x100 and drag is None:
   step={33:-BH/80,34:BH/80,38:-1,40:1,36:-1e4,35:1e4}.get(w)
   if step:wheel(step);return 0
  if msg==0x111 and w>>16==0x200 and editing is not None:finish()
  if msg==36:
   mm=(W.POINT*5).from_address(l)
   bound=W.RECT(0,0,round(440*DPI_SCALE),round(480*DPI_SCALE));u.AdjustWindowRect(ref(bound),style,False)
   mm[3].x=bound.right-bound.left;mm[3].y=bound.bottom-bound.top
   return 0
  if msg==5 and hwnd:
   if w==1:release()
   else:layout(l&65535,l>>16)
   return 0
  if msg==0x232:remember_size();return 0
  if msg==16:remember_size();finish();u.ShowWindow(P(h),0);release();persist();return 0
  if msg==17:remember_size();persist();return 1
  if msg==2:
   sh.Shell_NotifyIconW(2,ref(note));release();u.PostQuitMessage(0);return 0
 except Exception:log()
 return u.DefWindowProcW(h,msg,w,l)
class WC(C.Structure):
 _fields_=[('style',I),('proc',CALL),('ce',I),('we',I),('instance',P),('icon',P),('cursor',P),('bg',P),('menu',S),('name',S)]
inst=k.GetModuleHandleW(None)
icon=u.LoadImageW(None,str(root/'app.ico'),1,32,32,0x10)
small_icon=u.LoadImageW(None,str(root/'app.ico'),1,u.GetSystemMetrics(49),u.GetSystemMetrics(50),0x10) or icon
hand=u.LoadCursorW(None,32649)
wc=WC(3,proc,0,0,inst,icon,u.LoadCursorW(None,32512),None,None,name)
if not u.RegisterClassW(ref(wc)):raise C.WinError()
style=0x02cf0000
if not test and settings.get("window"):
 WIDTH=max(px(440),min(settings["window"][0],u.GetSystemMetrics(0)-18));HEIGHT=max(px(480),min(settings["window"][1],u.GetSystemMetrics(1)-86))
rect=W.RECT(0,0,WIDTH,HEIGHT);u.AdjustWindowRect(ref(rect),style,False)
hwnd=u.CreateWindowExW(0,name,NAME+'   ·   Synapse Labs',style,max(0,(u.GetSystemMetrics(0)-WIDTH)//2),max(0,(u.GetSystemMetrics(1)-HEIGHT)//2-20),rect.right-rect.left,rect.bottom-rect.top,None,None,inst,None)
if not hwnd:raise C.WinError()
if not test:layout(WIDTH,HEIGHT)
dark=I(1)
C.windll.dwmapi.DwmSetWindowAttribute(P(hwnd),20,ref(dark),4)
edit=u.CreateWindowExW(0,'EDIT','',0x40002002,0,0,65,28,hwnd,None,inst,None)
u.SendMessageW(edit,48,font(18,True),1);u.SendMessageW(edit,197,8,0)
note=Note();note.size=C.sizeof(note);note.window=hwnd;note.id=3;note.callback=0x8100;note.icon=small_icon
u.SendMessageW(P(hwnd),0x80,0,small_icon)
if test:
 settings['limits']=[245,20,5,0];settings['alerts']=False;settings['wifi']=25
 for j in range(60):
  update((('WLAN','Test',866,None,0,0),[1,14+j%6,20],84))
  samples[-1]=(awake()-2*(59-j),samples[-1][1],1)
 assert not sent
 update((('LAN','Test',100,None,0,0),[1,52,61],-1));assert {'Latenz','LAN'}<=sent
 update((('WLAN','Test',866,None,0,0),[1,12,16],14));assert 'WLAN' in sent
 for i in range(14):
  keys[str([17,57,30,32,31,16,18,19,20,21,22,23,24,25][i])]=[1485,912,754,388,235,153,95,88,56,31,19,18,9,5][i]
  apps[(['ROB RUN','Discord','Firefox','Roblox','Blender']+[f'App {j}' for j in range(9)])[i]]=[3954,2069,1243,920,729,219,196,185,123,107,86,81,57,39][i]
 settings.update({'limits':[700,100,5,3],'wifi':17,'alerts':True,'dpi':800,'period':3})
 period=3
 samples.clear()
 for j in range(60):
  update((('LAN','Realtek Gaming 2.5GbE Family Controller',1000,None,0,0),[j%3,14+(j*13%5)+(10 if j in (14,48) else 0),29],-1))
  samples[-1]=(awake()-2*(59-j),samples[-1][1],j%3)
 for j in range(400):
  tracker.sample(j*2,f'2026-12-16 20:{j//30%60:02}:{j*2%60:02}','Roblox','LAN',95 if j%90==50 else 18,1,2,1,int(j%70==3),2)
 tracker.finish();assert tracker.sessions[0]['spikes']==4 and games.cause(tracker.sessions[0])=='Internetweg'
 tracker.sessions+=[dict(tracker.sessions[0],game=n,spikes=x,home=x,path=0,kind=c) for n,x,c in (('Counter-Strike 2',0,'LAN'),('VALORANT',6,'WLAN'),('Minecraft',2,'LAN'),('Fortnite',0,'LAN'))]
 totals.update({'lan':10405,'down':3952123456,'up':251202128})
 totals['awake']=10405
 add_mouse(1,3,4);assert clicks.total()==1 and abs(totals['travel']-5)<0.001
 add_mouse(2,0,0);assert clicks.total()==1
 add_mouse(0x154,0,0);assert clicks.total()==5
 clicks.update({'Links':370,'Rechts':130,'Mitte':40});totals['travel']=490000
 record_hour('13');record_hour('13')
 assert sum(pair[0] for pair in totals['hourly'].values())==clicks.total()
 assert abs(sum(chart_values())-clicks.total())<.01
 chart_mode=1
 assert abs(sum(chart_values())-totals['travel']*.0254/settings['dpi'])<.01
 chart_mode=0
 totals['hourly']={str(i):[n,1000*n] for i,n in enumerate([8,3,1,0,0,0,0,5,12,19,29,44,21,16,27,42,37,29,41,95,71,45,0,0])}
 assert start_day(1,date(2026,1,1))=='2025-12-29'
 assert start_day(2,date(2026,1,1))=='2026-01-01'
 for i in range(10):
  page=min(i,8);settings['ready']=i<9
  target=P(u.GetDC(P(hwnd)))
  if not dc:
   dc=P(g.CreateCompatibleDC(target));bmp=image_buffer(target);g.SelectObject(dc,P(bmp));g.SelectObject(dc,P(g.GetStockObject(18)));g.SelectObject(dc,P(g.GetStockObject(8)));g.SetBkMode(dc,1)
  draw()
  from struct import pack
  hdr=pack('<IiiHHIIiiII',40,WIDTH,HEIGHT,1,32,0,0,0,0,0,0)
  bitmap=buf(WIDTH*HEIGHT*4)
  g.GetDIBits(dc,P(bmp),0,HEIGHT,bitmap,hdr,0)
  (data/f'{i}.bmp').write_bytes(pack('<2sIHHI',b'BM',54+len(bitmap),0,0,54)+hdr+bitmap.raw)
  u.ReleaseDC(P(hwnd),target)
 settings['ready']=True;draw()
 if '--bench' in sys.argv:
  import statistics
  class Usage(C.Structure):
   _fields_=[('size',D),('faults',D),('peak',U),('working',U),('extra',U*8)]
  def memory():
   stats=Usage();stats.size=C.sizeof(stats)
   C.windll.psapi.GetProcessMemoryInfo(P(-1),ref(stats),stats.size)
   return round(stats.working/1048576,2),u.GetGuiResources(P(-1),0)
  target=P(u.GetDC(P(hwnd)))
  temp=P(g.CreateCompatibleDC(target));im=image_buffer(target);g.SelectObject(temp,P(im))
  u.ReleaseDC(P(hwnd),target)
  page=0;draw()
  print('initial MB, GDI objects',memory())
  times=[];extra=[];steps=0
  for j in range(5):
   for requested in [1,6,2,3,4,5,'keys','keys','apps','apps',0]:
    if isinstance(requested,int):action('page',requested,0)
    else:action('toggle',requested,0)
    assert motion, 'motion not started'
    start=motion[3]
    for step in range(15):
     if not motion:break
     motion[3]=time.perf_counter()-step*.01667
     before=time.perf_counter();frame(temp);g.GdiFlush();times.append((time.perf_counter()-before)*1000)
     if step==3:extra.append(memory()[0])
     steps+=1
    assert surface is None and motion is None
   print('pass',j,memory())
  print(steps,'frames; peak MB',max(extra),'median ms',statistics.median(times),'p95',statistics.quantiles(times,n=20)[18],'max ms',max(times))
  g.DeleteDC(temp);g.DeleteObject(P(im))
 assert any(op==('page',5) for *_,op in hits)
 page=5;draw()
 for ind in range(5):
  before=list(settings['limits']),settings['wifi'];a,b=sliders[ind]
  action('drag',ind,a);assert limit(ind)==0
  slide(a+b);assert limit(ind)==limits[ind]
  assert before==(settings['limits'],settings['wifi']), 'slider applied while dragging'
  drop();assert limit(ind)==limits[ind] and drag is None
 action('edit',0,0);u.SetWindowTextW(P(edit),'837');finish();assert limit(0)==837
 page=6;draw();action('edit',5,0);u.SetWindowTextW(P(edit),'1600');finish();assert limit(5)==1600
 persist();assert load(statsfile,{})['days'][current]['awake']==10405
 for age in (1,7,31,400):
  d=(date.fromisoformat(current)-timedelta(days=age)).isoformat()
  days[d]=blank();days[d]['awake']=1;days[d]['clicks']['Links']=1
 for p in range(4):
  assert aggregate(p)['awake']==10405+sum(1 for dt in days if start_day(p,date.fromisoformat(current))<=dt<current)
 settings.update({'limits':[700,70,5,0],'alerts':True})
 sent.clear();messages.clear();first.clear();last_notice.clear();samples.clear();probes.clear();tcp_mode=False
 for j in range(10):update((('LAN','Test',1000,None,0,0),[0,21,-1],-1,'TCP'))
 assert not sent and not offline and loss==0
 update((('LAN','Test',1000,None,0,0),[0,-1,-1],-1,'TCP'))
 assert 'Verbindung' in sent and loss>5
 last_notice['Verbindung']-=301
 update((('LAN','Test',1000,None,0,0),[0,-1,-1],-1,'TCP'))
 assert events[0][1].startswith(T('Erinnerung'))
 update((('LAN','Test',1000,None,0,0),[0,18,-1],-1,'TCP'))
 assert 'Verbindung' not in sent and 'Fehltests' in sent
 for j in range(31):update((('LAN','Test',1000,None,0,0),[0,20,-1],-1,'TCP'))
 assert not sent and loss==0 and not messages
 update((('LAN','Test',1000,None,0,0),[25,210,-1],-1,'TCP'))
 assert 'Latenz' in sent
 print('TCP fallback, incident, reminder, recovery and latency rules OK')
 def fresh():
  global offline,fail_streak,tcp_mode,settling
  for c in (samples,probes,first,sent,messages,last_notice):c.clear()
  offline=tcp_mode=False;fail_streak=settling=0
 wire=('LAN','Test',1000,None,0,0)
 def ping_round(a,b,tcp=20):
  if max(a,b)>=0:update((wire,[0,a,b],-1,'Ping',(a,b)))
  else:update((wire,[0,tcp,-1],-1,'TCP',(a,b)))
 # 10 % loss spread over both targets has to be visible.
 settings['limits']=[700,0,5,0];fresh()
 for j in range(30):ping_round(-1 if j%10==3 else 15,-1 if j%10==7 else 16)
 assert loss==10 and 'Fehltests' in sent and not offline
 # One lost packet is no warning, one lost pair is loss but no outage or mode change.
 fresh()
 for j in range(30):ping_round(-1 if j==4 else 15,16)
 assert 0<loss<5 and 'Fehltests' not in sent
 fresh()
 for j in range(20):ping_round(*((-1,-1) if j==10 else (15,16)))
 assert loss==5 and not tcp_mode and not offline
 # A silent single target and filtered ICMP are no packet loss.
 fresh()
 for j in range(40):ping_round(15,-1 if j>=10 else 16)
 assert loss==0 and 'Fehltests' not in sent
 fresh()
 for j in range(10):ping_round(15,16)
 ping_round(-1,-1);ping_round(-1,-1)
 for j in range(5):update((wire,[0,20,-1],-1,'TCP',None))
 ping_round(-1,-1);assert tcp_mode and loss==0 and not sent
 ping_round(15,16);assert not tcp_mode and loss==0
 # Outages need two failed rounds and are ignored while the adapter connects.
 fresh();count=totals['episodes'];down_link=(('Offline','',0,None,0,0),[-1,-1,-1],-1,'Link',None)
 update(down_link);assert totals['episodes']==count and not offline
 update(down_link);assert totals['episodes']==count+1 and offline
 ping_round(15,16);assert not offline
 fresh();settling=awake()+SETTLE;tests=totals['verified']
 for j in range(5):update(down_link)
 assert totals['episodes']==count+1 and totals['verified']==tests and not sent and status=='Verbindung wird aufgebaut'
 ping_round(15,16);update(down_link);update(down_link);assert totals['episodes']==count+2
 # Damaged files fall back to the previous save.
 probe=data/'Reparatur.json'
 for f in data.glob('Reparatur*'):f.unlink()
 save(probe,{'n':1});save(probe,{'n':2});probe.write_bytes(bytes(40));assert load(probe,{})=={'n':1}
 probe.write_text('{"n"');probe.with_suffix('.bak').write_text('[]');assert load(probe,{'n':0})=={'n':0}
 for f in data.glob('Reparatur*'):f.unlink()
 print('Packet loss, filtered ping, outage count, slider and repair OK')
 # Licences
 public,private=brand['public_key'],os.getenv('NERVUS_TEST_KEY')
 assert not pro
 use_licence('NV1-AAAA');assert not pro and not licence_ok
 if private:
  today_=date.fromisoformat(current)
  for expires,wanted in ((today_-timedelta(days=30),False),(today_+timedelta(days=30),True),(None,True)):
   text=licensing.create(private,2 if expires is None else 1,expires,7);pro=False;use_licence(text);assert pro==wanted
   broken=text[:-1]+('A' if text[-1]!='A' else 'B') if False else text.replace(text[8:12],'QQQQ',1);pro=False;use_licence(broken);assert not pro
  use_licence(text);assert pro and licfile.exists()
  load_licence();assert licensing.active(licence)
  page=7;draw();assert any(op==('report',0) for *_,op in hits)
 assert report_worker('0001-01-01',current,german)==0
 assert report_worker('0001-01-01','0001-01-02',german)==1
 pro=False;page=7;draw();assert not any(op==('report',0) for *_,op in hits)
 settings['ready']=False;draw();assert {op[0] for *_,op in hits}=={'lang','toggle','ready'}
 settings['limits'][0]=0;link=('LAN','Test',1000,None,0,0);action('ready',0,0);assert settings['ready'] and settings['limits'][0]==1000
 action('toggle','start',0);assert startup_on();action('toggle','start',0);assert not startup_on()
 # One target silent for 40 s, then back: no warning, no loss.
 probes.clear();silent[:]=[False,False];lost_before=totals['lost']
 for j in range(60):note_probe((12,-1 if 10<=j<30 else 14),True)
 assert packet_loss()[0]==0 and totals['lost']==lost_before and not any(silent),(packet_loss(),totals['lost'],lost_before)
 # Single lost packets still count.
 for j in range(20):note_probe((12,-1 if j%5==0 else 14),True)
 assert packet_loss()[0]==4 and totals['lost']==lost_before+4
 # ICMP filtered while one target was silent already.
 probes.clear();base=totals['lost']
 for j in range(4):note_probe((12,-1),True)
 for j in range(3):note_probe((-1,-1),False)
 note_probe(None,True);assert totals['lost']==base and packet_loss()[0]==0;tcp_mode=False;silent[:]=[False,False]
 print('Licence, report, setup and autostart OK')
 if lang.missing:print('UNTRANSLATED',sorted(lang.missing))
 if '--sizes' in sys.argv:
  target=P(u.GetDC(P(hwnd)))
  from struct import pack
  def canvas(w,h):
   global dc,bmp
   layout(w,h)
   dc=P(g.CreateCompatibleDC(target));bmp=image_buffer(target);g.SelectObject(dc,P(bmp));g.SelectObject(dc,P(g.GetStockObject(18)));g.SelectObject(dc,P(g.GetStockObject(8)));g.SetBkMode(dc,1)
  def snap(file):
   hdr=pack('<IiiHHIIiiII',40,WIDTH,HEIGHT,1,32,0,0,0,0,0,0);bitmap=buf(WIDTH*HEIGHT*4);g.GdiFlush()
   g.GetDIBits(dc,P(bmp),0,HEIGHT,bitmap,hdr,0);(data/(file+'.bmp')).write_bytes(pack('<2sIHHI',b'BM',54+len(bitmap),0,0,54)+hdr+bitmap.raw)
  faults=set();checked=0;shots=os.getenv('NERVUS_SHOTS','')
  def inspect(label):
   # Cut text, overlapping text and buttons outside the window are layout errors.
   global checked
   seen=[]
   for text,x,y,w,h,room,area in trace:
    if w>room+1 and text not in names_ok:faults.add((label,'cut',text[:60],round(w),round(room)))
    if x<-1 or x+min(w,room)>LW+1 or not area and y+h>LH+1:faults.add((label,'outside',text[:60],round(x),round(y)))
    seen.append((x,y,min(w,room),h,text,area))
   for a in range(len(seen)):
    for b in range(a):
     p=seen[a];q=seen[b]
     if (p[5] is None)!=(q[5] is None):continue
     if min(p[0]+p[2],q[0]+q[2])-max(p[0],q[0])>2 and min(p[1]+p[3],q[1]+q[3])-max(p[1],q[1])>4:faults.add((label,'overlap',p[4][:40],q[4][:40]))
   for a,b,c,d,op in hits:
    if a<-1 or b<-1 or c>LW+1 or d>LH+1:faults.add((label,'button',str(op)))
   checked+=1
  names_ok=set()
  trace=[];full_data=list(tracker.sessions)
  for target_w,target_h in [(440,480),(520,900),(620,560),(760,620),(866,693),(999,600),(1000,560),(1172,708),(1414,700),(1080,1800),(1920,1040),(2560,1392),(3440,1340)]:
   canvas(target_w,target_h)
   for studio in (True,False):
    palette()
    for pro in (False,True):
     if pro and not licence:continue
     for item in range(11):
      settings['ready']=item!=9;page=9 if item==10 else min(item,8);scroll=0.;offset=0;draw()
      tag=f'{target_w}x{target_h}-{item}'
      inspect(tag+(' klassisch' if not studio else '')+(' pro' if pro else ''))
      if studio and not pro and (f'{target_w}x{target_h}' in shots.split(',')):
       snap(tag)
       if scroll_max:
        # Every part of the page is reachable.
        scroll=1e9;draw();assert scroll==scroll_max and scroll_max>0;snap(tag+'-unten');scroll=0.
      if settings['ready'] and page in (5,6):
       for which in (range(5) if page==5 else (5,)):
        draw();action('edit',which,0)
        coords=W.RECT();u.GetWindowRect(P(edit),ref(coords));u.MapWindowPoints(None,P(hwnd),ref(coords),2)
        assert px(HEAD)<=coords.top and coords.bottom<=px(LH-FOOT) and coords.left>=px(RAIL) and coords.right<=WIDTH,(tag,which,coords.left,coords.top,coords.right,coords.bottom,edits[which],scroll,HEAD,FOOT,LH,u.GetWindowLongW(P(edit),-16)&0x40000000)
        finish(False)
       scroll=0.
      if settings['ready'] and page==6 and target_h>=700 and target_w>=1000:assert len([op for *_,op in hits if op[0]=='hour'])==24
   settings['ready']=True;studio=True;palette();pro=False
   # Wheel, scroll bar and collapsed navigation
   page=5;scroll=0.;draw()
   if scroll_max:
    wheel(1);assert scroll>0;wheel(-9);assert scroll==0
    draw();mouse=LW-6,LH-FOOT-1;action('bar',0,mouse[0]);assert scroll>=scroll_max-1 and drag=='bar';drop();assert drag is None;scroll=0.
   draw();assert {i for *_,(code,i) in hits if code=='page'}>=set(range(9));page=9;draw();assert sum(op[0]=='rich' for *_,op in hits)>=9 or scroll_max;page=5;draw()
   for item in range(9):
    hover=('page',item);draw()
   if RAIL<100:assert tip;inspect('tip')
   hover=None
   # Every step of the opening animation, over the window and over the first start
   for first_start in (False,True):
    settings['ready']=not first_start;scroll=0.;splash=[0,None]
    for moment in (0,.2,.4,.6,.8,1.1,1.43,1.65,1.9):
     splash_draw(moment)
     if f'{target_w}x{target_h}' in shots.split(','):snap(f'{target_w}x{target_h}-start{int(first_start)}-{moment}')
    splash_release();splash=None
   settings['ready']=True
   print('size',target_w,target_h,'scale',scale,'content',round(CW),'GDI',u.GetGuiResources(P(-1),0))
   release()
  trace=None
  print('LAYOUT',checked,'views,',len(faults),'faults')
  for f in sorted(faults):print('  ',*f)
  u.ReleaseDC(P(hwnd),target)
 # The Discord card: plain, in a game and paused. No device name ever appears.
 samples.clear();card=rich_card();assert 'state' not in card and len(card['details'])>1
 link=('LAN','Realtek Gaming',1000,None,0,0);status='Verbindung stabil';loss=0
 samples.extend((awake()-2*i,15,1) for i in range(9,-1,-1));card=rich_card()
 assert card['details']==('Ping 15 ms  ·  0 % Verlust' if german else 'Ping 15 ms  ·  0 % loss'),card
 assert card['state']==('Verbindung stabil  ·  LAN 1 Gbit/s' if german else 'Connection stable  ·  LAN 1 Gbit/s'),card
 settings['games']=True;settings['rich']={'spikes':2,'link':0}
 for i in range(5):tracker.sample(awake()-8+2*i,stamp(),'Roblox','LAN',15,1,0,0,0,2)
 card=rich_card();assert card['details'].startswith('Roblox  ·  Ping 15 ms') and card['state'].endswith('Keine Spitzen' if german else 'No spikes') and 'Realtek' not in str(card),card
 loss=3.25;status='Hohe Latenz';tracker.current['spikes']=4;card=rich_card();assert card['assets']['small_image']=='warn' and card['state'].endswith('4 Spitzen' if german else '4 spikes') and ('3,2 %' if german else '3.2 %') in card['details'],card
 settings['games']=False;assert 'Roblox' not in str(rich_card())
 paused=True;assert rich_card()['assets']['small_image']=='paused' and 'state' not in rich_card();paused=False;tracker.current=None
 # Own choice: statistics only, a single line, nothing at all
 for key,*_ in RICH:action('rich',(key,0),0)
 card=rich_card();assert 'details' not in card and 'state' not in card and 'status_display_type' not in card
 action('rich',('keys',2),0);card=rich_card();assert card['details'].endswith(T('Insgesamt')) and ('Tastendrücke' if german else 'key presses') in card['details'],card
 action('richperiod',0,0);assert rich_card()['details'].endswith(T('Heute'))
 action('toggle','rich_button',0);action('toggle','rich_timer',0);card=rich_card();assert 'buttons' not in card and 'timestamps' not in card
 for key,*_ in RICH:action('rich',(key,1),0)
 real=awake;turns=set()
 for i in range(8):
  awake=lambda shift=i*15:real()+shift
  turns.add(rich_card()['details'])
 awake=real;assert 3<=len(turns)<=8 and all(2<=len(t)<=128 for t in turns),turns;print('Discord',sorted(turns))
 assert len({k for k in rich_values()})>=12,rich_values().keys()
 for bad in (None,[],{'ping':7}):settings['rich']=bad;rich_card()
 settings['rich']={};settings['rich_period']=3;print('FEHLT',sorted(lang.missing))
 print('OK',measure(),len(hits),len(keys),[aggregate(p)['awake'] for p in range(4)]);sys.exit()
persist();tray();sync_device()
C.windll.wtsapi32.WTSRegisterSessionNotification(P(hwnd),0)
u.SetTimer(P(hwnd),1,1000,None)
if '--tray' not in sys.argv or not settings['ready']:show()
tick()
m=W.MSG()
while u.GetMessageW(ref(m),None,0,0)>0:
 if editing is not None and m.message==256 and m.wParam in (13,27,38,40):
  if m.wParam in (13,27):finish(m.wParam==13)
  else:
   value=C.create_unicode_buffer(32);u.GetWindowTextW(P(edit),value,32)
   if value.value.isdecimal():u.SetWindowTextW(P(edit),str(max(0,min(limits[editing],int(value.value)+(1 if m.wParam==38 else -1)))))
  continue
 u.TranslateMessage(ref(m));u.DispatchMessageW(ref(m))
tick_time();persist()
if tracker.finish():save_sessions()
pool.shutdown(wait=True);rich.close()
