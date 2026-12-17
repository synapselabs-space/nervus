import ctypes as c,uuid,sys
from pathlib import Path
p=c.c_void_p;r=c.byref;lib=c.windll.ole32
def guid(s):return c.create_string_buffer(uuid.UUID(s).bytes_le)
def check(hr):
 if hr<0:raise OSError(hex(hr & 0xffffffff))
def call(obj,n,*args):
 fn=c.cast(obj,c.POINTER(c.POINTER(p)))[0][n]
 check(c.WINFUNCTYPE(c.c_int,*([p]*(len(args)+1)))(fn)(obj,*args))
check(lib.CoInitializeEx(None,2))
obj=p();check(lib.CoCreateInstance(guid('00021401-0000-0000-c000-000000000046'),None,1,guid('000214f9-0000-0000-c000-000000000046'),r(obj)))
file=p();call(obj,0,guid('0000010b-0000-0000-c000-000000000046'),r(file))
path=c.create_unicode_buffer(sys.argv[1]);call(file,5,path,2)
store=p();call(obj,0,guid('886d8eeb-8cf2-4446-8d02-cdba1dbdcf99'),r(store))
key=c.create_string_buffer(uuid.UUID('9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3').bytes_le+b'\x05\x00\x00\x00')
value=c.create_string_buffer(24);c.c_ushort.from_buffer(value).value=31
text=c.create_unicode_buffer(sys.argv[2]);p.from_buffer(value,8).value=c.addressof(text)
call(store,6,key,value);call(store,7);call(file,6,path,1)
c.windll.shell32.SHChangeNotify(0x2000,5,path,None)
