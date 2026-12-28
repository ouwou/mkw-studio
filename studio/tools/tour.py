"""Run the studio's self-test on an invisible Windows desktop.  tour.py <out folder> [track]"""
import ctypes as C, sys, os, time
from ctypes import wintypes as W
u=C.WinDLL('user32',use_last_error=True); k=C.WinDLL('kernel32',use_last_error=True)
u.CreateDesktopW.restype=W.HANDLE; u.CreateDesktopW.argtypes=[W.LPCWSTR,C.c_void_p,C.c_void_p,W.DWORD,W.DWORD,C.c_void_p]; k.WaitForSingleObject.argtypes=[W.HANDLE,W.DWORD]; k.TerminateProcess.argtypes=[W.HANDLE,W.UINT]
class SI(C.Structure): _fields_=[('cb',W.DWORD),('r',W.LPWSTR),('desk',W.LPWSTR),('title',W.LPWSTR)]+[(f'd{i}',W.DWORD) for i in range(8)]+[('show',W.WORD),('n',W.WORD),('p',C.c_void_p),('i',W.HANDLE),('o',W.HANDLE),('e',W.HANDLE)]
class PI(C.Structure): _fields_=[('hp',W.HANDLE),('ht',W.HANDLE),('pid',W.DWORD),('tid',W.DWORD)]
out=os.path.abspath(sys.argv[1]); os.makedirs(out,exist_ok=True)
log=os.path.join(out,'log.txt')
if os.path.exists(log): os.remove(log)
os.environ['MKW_STUDIO_MUTE']='1'; os.environ['MKW_STUDIO_TOUR']=out; os.environ['MKW_STUDIO_SETTINGS']=os.path.join(out,'settings.json')
exe=os.environ.get('MKW_STUDIO_EXE') or os.path.join(os.path.dirname(os.path.abspath(__file__)),'../target/app/release/mkw-studio.exe')
d=u.CreateDesktopW('mkwtest',None,None,0,0x1FF,None); s=SI(); s.cb=C.sizeof(SI); s.desk='mkwtest'; p=PI()
cmd=f'"{os.path.abspath(exe)}"'+''.join(f' "{os.path.abspath(a)}"' for a in sys.argv[2:])
assert k.CreateProcessW(None,C.create_unicode_buffer(cmd),None,None,False,0,None,None,C.byref(s),C.byref(p)),C.get_last_error()
if k.WaitForSingleObject(p.hp,int(os.environ.get('MKW_STUDIO_TOUR_MS','28000'))): k.TerminateProcess(p.hp,1); print('took too long, stopped')
print(open(log,encoding='utf8').read().encode('ascii','replace').decode() if os.path.exists(log) else 'no log')
