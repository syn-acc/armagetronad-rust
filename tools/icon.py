"""Draws src/rcl.ico: a maze the way players ride one, a single trail folding back against its own walls.

    python tools/icon.py [picture.png]        (needs Chrome, Pillow and numpy)

One cell is the gap between two walls ridden side by side. A cycle needs CYCLE_DELAY between two turns, here
three cells (two at 16 pixels), so no stretch is shorter than that. In the large picture every pocket is
exactly one delay wide, which makes all binds the same length. The trail rides in from outside and gets back
out, both flush with the edge of the square; the live end is white.
16 and 24 are drawn from straight above on whole pixels; the angled view turns to mush there.
"""
import io, os, struct, subprocess, sys, tempfile
import numpy as np
from PIL import Image
Y = '#EEFF41'
CHROME = os.environ.get('CHROME', r'C:\Program Files\Google\Chrome\Application\chrome.exe')
RIDES = {'large': ([(13, 12), (13, 0), (9, 0), (9, 3), (12, 3), (12, 12), (1, 12), (1, 9), (4, 9), (4, 6), (1, 6), (1, 1), (7, 1), (7, 7), (10, 7), (10, 10), (6, 10), (6, 2), (2, 2), (2, 5), (5, 5), (5, 11), (11, 11), (11, 4), (8, 4), (8, 0), (0, 0), (0, 13), (13, 13)], 3),
         'small': ([(7, 6), (1, 6), (1, 1), (4, 1), (4, 5), (7, 5), (7, 0), (0, 0), (0, 7), (7, 7)], 3),
         'tiny': ([(0, 4), (0, 0), (4, 0), (4, 2), (2, 2), (2, 4)], 2)}

def wrap(k,body,defs='',small=False):
    hi='' if small else f'<rect x="1.5" y="1.5" width="253" height="253" rx="54.5" fill="none" stroke="url(#{k}e)" stroke-width="3"/>'
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256"><defs>
<linearGradient id="{k}b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#33383d"/><stop offset="1" stop-color="#121416"/></linearGradient>
<linearGradient id="{k}e" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".28"/><stop offset=".5" stop-color="#fff" stop-opacity=".04"/><stop offset="1" stop-color="#fff" stop-opacity=".06"/></linearGradient>
<filter id="{k}g" x="-60%" y="-60%" width="220%" height="220%"><feGaussianBlur stdDeviation="13"/></filter>
<clipPath id="{k}c"><rect width="256" height="256" rx="56"/></clipPath>{defs}</defs>
<g clip-path="url(#{k}c)"><rect width="256" height="256" fill="url(#{k}b)"/>{body}</g>{hi}</svg>'''
def cells(path,k):
    """every cell of the trail in order; refuses a path a cycle could not ride"""
    o=[tuple(path[0])]
    for i,(a,b) in enumerate(zip(path,path[1:])):
        d=((b[0]>a[0])-(b[0]<a[0]),(b[1]>a[1])-(b[1]<a[1])); assert d[0]==0 or d[1]==0
        n=abs(b[0]-a[0])+abs(b[1]-a[1]); assert n>=k,('turns too close',a,b)
        for _ in range(n): o.append((o[-1][0]+d[0],o[-1][1]+d[1]))
    assert len(set(o))==len(o),'rides into its own wall'
    w,h=max(x for x,_ in o),max(y for _,y in o)
    for x,y in(o[0],o[-1]): assert x in(0,w) or y in(0,h),'an end is boxed in'   # from outside to outside
    return o
def mix(a,b,t): return '#'+''.join(f'{round(int(a[i:i+2],16)*(1-t)+int(b[i:i+2],16)*t):02x}' for i in(1,3,5))
def iso(k,s,name,flip=lambda x,y:(x,y),h=None,wid=.66,q=.84,span=226):
    path,tk=RIDES[name]; c=cells([flip(*p) for p in path],tk)
    mx,my=min(x for x,_ in c),min(y for _,y in c); c=[(x-mx,y-my) for x,y in c]
    nx,ny=max(x for x,_ in c)+1,max(y for _,y in c)+1
    L=len(c); t={}
    for i,(x,y) in enumerate(c):
        f=max(0,1-(L-1-i)/(L*.07)) if not s else 0
        t[2*x,2*y]=f
        if i: t[x+c[i-1][0],y+c[i-1][1]]=f
    g=1-wid; X=lambda i:(i//2)+(wid if i%2 else 0)
    Tx,Ty=nx-g,ny-g; A=span/(Tx+Ty); h=h or 1.7*A
    Fx=nx-g; top=(256-((Fx+Ty)*A*q+h))/2+h; left=(256-(Fx+Ty)*A)/2+Ty*A
    pr=lambda x,y,z=0:(left+(x-y)*A,top+(x+y)*A*q-z)
    def poly(ps,col): return 'M'+' L'.join(f'{x:.2f} {y:.2f}' for x,y in ps)+'Z',col
    out=[]; m=.45
    F=[pr(-m,-m),pr(Fx+m,-m),pr(Fx+m,Ty+m),pr(-m,Ty+m)]
    b=''
    if not s: b+=f'<path d="{poly(F,0)[0]}" fill="{Y}" opacity=".42" filter="url(#{k}g)"/><path d="{poly(F,0)[0]}" fill="#14170a"/>'
    hi='#ffffff'; 
    for z in range(2*nx+2*ny):
        for i in range(2*nx-1):
            j=z-i
            if (i,j) not in t: continue
            f=t[i,j]; x0,x1,y0,y1=X(i),X(i+1),X(j),X(j+1)
            if (i,j+1) not in t: out.append(poly([pr(x0,y1),pr(x1,y1),pr(x1,y1,h),pr(x0,y1,h)],mix('#7d8a16','#aeb5a0',f)))
            if (i+1,j) not in t: out.append(poly([pr(x1,y0),pr(x1,y1),pr(x1,y1,h),pr(x1,y0,h)],mix('#3f460b','#7c8270',f)))
            out.append(poly([pr(x0,y0,h),pr(x1,y0,h),pr(x1,y1,h),pr(x0,y1,h)],mix(Y,hi,f)))
    sw=.6 if not s else .3
    # neighbours of one colour in one path keeps the file small
    p=c_=None; 
    for d,col in out:
        if col==c_: p+=d
        else:
            if p: b+=f'<path d="{p}" fill="{c_}" shape-rendering="crispEdges"/>'
            p,c_=d,col
    b+=f'<path d="{p}" fill="{c_}" shape-rendering="crispEdges"/>'
    return wrap(k,b,'',s)
def flat(k,s):
    """straight from above, on whole pixels"""
    u=256/s; path,tk=RIDES['small' if s==24 else 'tiny']; cells(path,tk)
    o=1 if s==24 else 2     # middle of the first two-pixel wall
    d='M'+' L'.join(f'{(o+3*x)*u:.3f} {(o+3*y)*u:.3f}' for x,y in path)
    return wrap(k,f'<path d="{d}" fill="none" stroke="{Y}" stroke-width="{2*u:.3f}" stroke-linecap="square"/>','',s)
def icon(k,z):
    if z<32: return flat(k,z)
    if z==32: return iso(k,z,'small',wid=.62,span=240,h=22)
    return iso(k,0,'large',span=222,wid=.7)
def few(im,n=255):
    """256 colours, picked by k-means with see-through edges kept; the small error is spread as fine noise"""
    a=np.asarray(im).astype(np.float32); p=a.copy(); p[...,:3]*=a[...,3:]/255; v=p.reshape(-1,4); R=np.random.default_rng(1)
    u,c=np.unique(v,axis=0,return_counts=True); w=c**.5; C=u[R.choice(len(u),n,replace=False,p=w/w.sum())]
    near=lambda x:np.concatenate([((x[i:i+4096,None]-C[None])**2).sum(2).argmin(1) for i in range(0,len(x),4096)])
    for _ in range(25):
        l=near(u); W=np.bincount(l,w,n); C=np.stack([np.bincount(l,w*u[:,j],n)/np.maximum(W,1e-6) for j in range(4)],1); C[W==0]=u[R.integers(len(u),size=(W==0).sum())]
    B=np.array([[0,8,2,10],[12,4,14,6],[3,11,1,9],[15,7,13,5]])/16-.47
    d=np.tile(B,(64,64))[...,None]*3*(a[...,3:]==255); l=near((p+d*np.array([1,1,1,0])).reshape(-1,4)).astype(np.uint8)
    l[v[:,3]==0]=n; A=np.append(C[:,3],0); q=np.vstack([C,np.zeros(4)]); q[:,:3]*=255/np.maximum(q[:,3:],1)
    q=np.clip(q.round(),0,255).astype(np.uint8); o=Image.fromarray(l.reshape(256,256),'P'); o.putpalette(q[:,:3].tobytes()); o.info['transparency']=bytes(q[:,3]); return o
def main():
    Z=[16,24,32,48,256]; W=sum(Z); x=0; h='<style>body{margin:0}svg{position:absolute;top:0}</style>'
    for z in Z: h+=icon(f'i{z}',z).replace('<svg ',f'<svg style="left:{x}px" width="{z}" height="{z}" ',1); x+=z
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        f,o=os.path.join(tmp,'i.html'),os.path.join(tmp,'i.png'); open(f,'w').write(h)
        # four times too large without soft edges, then scaled down: no seams between wall pieces
        subprocess.run([CHROME,'--headless=new','--disable-gpu','--hide-scrollbars','--no-first-run','--force-device-scale-factor=4','--default-background-color=00000000',f'--user-data-dir={tmp}/p',f'--screenshot={o}',f'--window-size={max(W,500)},256','file:///'+f.replace('\\','/')],capture_output=True,timeout=50)
        im=Image.open(o).convert('RGBa'); im=im.resize((im.width//4,im.height//4),Image.Resampling.BOX).convert('RGBA')
    x=0; parts=[]
    for z in Z:
        c=im.crop((x,0,x+z,z)); x+=z
        if z==256:
            b=io.BytesIO(); few(c).save(b,'PNG',optimize=True); d=b.getvalue()
            if sys.argv[1:]: c.save(sys.argv[1])
        else: d=struct.pack('<IiiHHIIiiII',40,z,z*2,1,32,0,0,0,0,0,0)+c.transpose(Image.Transpose.FLIP_TOP_BOTTOM).tobytes('raw','BGRA')+bytes((z+31)//32*4*z)
        parts.append((z,d))
    at=6+16*len(parts); head=struct.pack('<HHH',0,1,len(parts)); body=b''
    for z,d in parts: head+=struct.pack('<BBBBHHII',z%256,z%256,0,0,1,32,len(d),at+len(body)); body+=d
    p=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','src','rcl.ico'); open(p,'wb').write(head+body); print('rcl.ico',len(head+body),'bytes')
if __name__=='__main__': main()
