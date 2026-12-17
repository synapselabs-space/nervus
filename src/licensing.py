# Offline licence keys. The app only contains the public key and can never create keys.
import base64, ctypes as C, hashlib, struct
from datetime import date, timedelta

EPOCH = date(2026, 1, 1)
GRACE = 3
PLANS = {1: 'Abo', 2: 'Dauerhaft'}
PREFIX = 'NV1'
P = C.c_void_p


def _bcrypt(name, *args):
    f = getattr(C.windll.bcrypt, name)
    f.restype = C.c_long
    status = f(*args)
    if status:
        raise OSError(name + ' ' + hex(status & 0xffffffff))


class _Key:
    def __init__(self, blob=None, kind='ECCPUBLICBLOB'):
        self.alg, self.key = P(), P()
        _bcrypt('BCryptOpenAlgorithmProvider', C.byref(self.alg), C.c_wchar_p('ECDSA_P256'), None, 0)
        if blob is None:
            _bcrypt('BCryptGenerateKeyPair', self.alg, C.byref(self.key), 256, 0)
            _bcrypt('BCryptFinalizeKeyPair', self.key, 0)
        else:
            _bcrypt('BCryptImportKeyPair', self.alg, None, C.c_wchar_p(kind), C.byref(self.key), blob, len(blob), 0)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        if self.key:
            C.windll.bcrypt.BCryptDestroyKey(self.key)
        C.windll.bcrypt.BCryptCloseAlgorithmProvider(self.alg, 0)

    def export(self, kind):
        out, n = C.create_string_buffer(200), C.c_ulong()
        _bcrypt('BCryptExportKey', self.key, None, C.c_wchar_p(kind), out, 200, C.byref(n), 0)
        return out.raw[:n.value]


def new_pair():
    """Returns (private, public) as hex. Used only by the licence tool."""
    with _Key() as k:
        private = k.export('ECCPRIVATEBLOB')
    return private[8:].hex(), private[8:72].hex()


def create(private_hex, plan, expires=None, serial=0):
    """Used only by the licence tool."""
    raw = bytes.fromhex(private_hex)
    payload = struct.pack('<BBHI', 1, plan, (expires - EPOCH).days if expires else 0, serial)
    digest = hashlib.sha256(payload).digest()
    sig, n = C.create_string_buffer(64), C.c_ulong()
    with _Key(struct.pack('<II', 0x32534345, 32) + raw, 'ECCPRIVATEBLOB') as k:
        _bcrypt('BCryptSignHash', k.key, None, digest, 32, sig, 64, C.byref(n), 0)
    text = base64.b32encode(payload + sig.raw).decode().rstrip('=')
    return PREFIX + '-' + '-'.join(text[i:i + 8] for i in range(0, len(text), 8))


def check(text, public_hex):
    """Returns the licence as a dict, or raises ValueError for anything not signed by us."""
    text = ''.join(c for c in text.upper() if c.isascii() and c.isalnum())
    if not text.startswith(PREFIX) or len(text) > 200:
        raise ValueError('format')
    text = text[len(PREFIX):]
    try:
        raw = base64.b32decode(text + '=' * (-len(text) % 8))
    except ValueError:
        raise ValueError('format') from None
    if len(raw) != 72 or not public_hex:
        raise ValueError('format')
    payload, sig = raw[:8], raw[8:]
    try:
        with _Key(struct.pack('<II', 0x31534345, 32) + bytes.fromhex(public_hex)) as k:
            _bcrypt('BCryptVerifySignature', k.key, None, hashlib.sha256(payload).digest(), 32, sig, 64, 0)
    except OSError:
        raise ValueError('signature') from None
    version, plan, days, serial = struct.unpack('<BBHI', payload)
    if version != 1 or plan not in PLANS:
        raise ValueError('format')
    return {'plan': plan, 'serial': serial, 'expires': EPOCH + timedelta(days=days) if days else None}


def active(licence, today=None):
    if not licence:
        return False
    return licence['expires'] is None or (today or date.today()) <= licence['expires'] + timedelta(days=GRACE)
