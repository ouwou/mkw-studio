"""A small MCP client for trying the studio's server.  from mcp_client import Studio; s=Studio(folder); s('status')"""
import subprocess, json, base64, os, sys, time
ROOT=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../target'); EXE=os.path.abspath(next((p for p in (ROOT+'/app/release/mkw-studio.exe',ROOT+'/release/mkw-studio.exe') if os.path.exists(p)),ROOT+'/release/mkw-studio.exe'))
class Studio:
    def __init__(s,folder,settings=None,quiet=False):
        s.dir=os.path.abspath(folder); os.makedirs(s.dir,exist_ok=True); p=os.path.join(s.dir,'settings.json')
        if settings is not None: json.dump(settings,open(p,'w'))
        e=dict(os.environ,MKW_STUDIO_SETTINGS=p,MKW_STUDIO_MUTE='1'); s.err=open(os.path.join(s.dir,'err.txt'),'w')
        s.p=subprocess.Popen([EXE,'--mcp'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=s.err,env=e,encoding='utf8'); s.n=0; s.pics=0; s.quiet=quiet; s.failed=[]
        s.info=s.ask('initialize',{'protocolVersion':'2025-06-18','capabilities':{},'clientInfo':{'name':'test','version':'1'}}); s.send({'jsonrpc':'2.0','method':'notifications/initialized'})
    def send(s,m): s.p.stdin.write(json.dumps(m)+'\n'); s.p.stdin.flush()
    def ask(s,method,params):
        s.n+=1; s.send({'jsonrpc':'2.0','id':s.n,'method':method,'params':params})
        while True:
            l=s.p.stdout.readline()
            if not l: raise SystemExit('the server is gone: '+open(s.err.name).read()[-2000:])
            m=json.loads(l)
            if m.get('id')==s.n: return m.get('result',m.get('error'))
    def __call__(s,tool,show=500,bad=False,**a):
        t=time.time(); r=s.ask('tools/call',{'name':tool,'arguments':a}); t=time.time()-t; text=''; s.shots=[]
        for c in r.get('content',[{'type':'text','text':json.dumps(r)}]):
            if c['type']=='text': text+=c['text']
            else:
                s.pics+=1; p=os.path.join(s.dir,f'{s.pics:03}-{tool}.jpg'); open(p,'wb').write(base64.b64decode(c['data'])); s.shots.append(p)
        err=r.get('isError',False) or 'content' not in r
        if err!=bad: s.failed.append((tool,text[:300]))
        if show: print(('ok ' if err==bad else 'BAD'),f'{t:5.1f}s',tool,json.dumps(a)[:110],'\n      ',text[:show].replace('\n','\n       ').encode('ascii','replace').decode(),*[os.path.basename(x) for x in s.shots])
        try: return json.loads(text)
        except ValueError: return text
    def close(s):
        s.p.stdin.close(); s.p.wait(40); print('failed:',s.failed or 'nothing')
