// All GPU programs. Colours are worked out in display space in a high-range buffer; the last pass compresses the light
// without changing its hue, so crowded areas grow richer in colour instead of turning white.
const noise = /* glsl */ `
float h3(vec3 p){ p=fract(p*.1031); p+=dot(p,p.zyx+31.32); return fract((p.x+p.y)*p.z); }
float n3(vec3 p){ vec3 i=floor(p),f=fract(p); f=f*f*(3.-2.*f);
  return mix(mix(mix(h3(i),h3(i+vec3(1,0,0)),f.x),mix(h3(i+vec3(0,1,0)),h3(i+vec3(1,1,0)),f.x),f.y),
             mix(mix(h3(i+vec3(0,0,1)),h3(i+vec3(1,0,1)),f.x),mix(h3(i+vec3(0,1,1)),h3(i+vec3(1,1,1)),f.x),f.y),f.z); }
float fbm(vec3 p){ float a=.5,s=0.; for(int i=0;i<5;i++){ s+=a*n3(p); p=p*2.03+vec3(1.7,9.2,3.1); a*=.5; } return s; }
`
// Reads where a node is right now. Every program that draws nodes or links uses it, so they can never disagree.
const place = /* glsl */ `
uniform sampler2D uA, uB, uC, uD, uE; // E: middle of its universe, how fast that turns; A: from, light; B: to, seed; C: colour, emphasis; D: size (negative: needs attention), born, document time, flash until
uniform float uMorph, uTime, uDrift, uUntil, uClock, uRich, uFlat;
// A subject is a range of one colour, not a flat tone: single points run from deep to nearly white.
vec3 rich(vec3 c, vec3 p, float s){
  float a=uRich*(.12*sin(p.x*2.6+p.y*1.9+1.)+.08*sin(p.z*3.4-p.y*2.8)+.14*(s-.5)), t=fract(s*7.31), k=.57735; vec3 v=vec3(k);
  c=max(c*cos(a)+cross(v,c)*sin(a)+v*dot(v,c)*(1.-cos(a)),0.); return mix(c,mix(c*c*.9,c,smoothstep(0.,.40,t))+(max(c.r,max(c.g,c.b))-c)*.80*smoothstep(.66,1.,t),uRich);
}
// The black hole. uHole is the radius of its shadow (0: there is none), uOrbit how far everything has fallen around it.
uniform float uHole, uOrbit; const vec3 AXIS=vec3(-.09983,.99500,0.);
vec3 spin(vec3 p, float a){ return p*cos(a)+cross(AXIS,p)*sin(a)+AXIS*dot(AXIS,p)*(1.-cos(a)); }
vec3 orbit(vec3 p){ if(uOrbit==0.||uHole<=0.) return p; return spin(p,uOrbit*pow(uHole/max(.3,length(p-AXIS*dot(p,AXIS))),1.5)); }
// Light from behind the hole reaches the eye on a bent path, so it is seen beside the hole. "under" is the second, fainter image on the far side.
vec4 lens(vec4 mv, bool under, inout float seen){
  if(uHole<=0.) return mv;
  vec3 h=viewMatrix[3].xyz; float L=-h.z, S=-mv.z, D=S-L; if(D<=0.) return mv;
  vec2 o=h.xy/L, b=mv.xy/S-o; float m=max(length(b),1e-4), q=sqrt(m*m+3.08*uHole*D/(L*S)), t=(under?m-q:m+q)*.5;
  seen*=smoothstep(uHole*.96,uHole*1.04,abs(t)*L); mv.xy=(b/m*t+o)*S; return mv;
}
// In a multiverse every universe turns around its own middle.
uniform float uTurn;
vec3 turn(vec3 o, float w){ float a=uTurn*w, x=cos(a), y=sin(a); if(uFlat>.5) o.xy=mat2(x,-y,y,x)*o.xy; else o.xz=mat2(x,-y,y,x)*o.xz; return o; }
ivec2 at(float i){ int w=textureSize(uA,0).x; int k=int(i+.5); return ivec2(k%w,k/w); }
vec3 where(float i){
  ivec2 c=at(i); vec4 a=texelFetch(uA,c,0), b=texelFetch(uB,c,0);
  float t=clamp(uMorph*1.45-b.w*.45,0.,1.); t=t*t*t*(t*(t*6.-15.)+10.);
  float s=b.w*6.283; vec3 p=mix(a.xyz,b.xyz,t); if(t>0.&&t<1.){ float w=sin(t*3.1416)*(.5+.9*b.w), x=cos(w), y=sin(w); if(uFlat>.5) p.xy=mat2(x,y,-y,x)*p.xy; else p.xz=mat2(x,y,-y,x)*p.xz; } // travel on a curve, not straight
  if(uTurn>0.){ vec4 e=texelFetch(uE,c,0); p=e.xyz+turn(p-e.xyz,e.w); }
  return orbit(p)+uDrift*vec3(sin(uTime*.31+s*3.),cos(uTime*.27+s*5.),sin(uTime*.23+s*7.));
}
`
const fog = /* glsl */ `
uniform float uFog, uDist, uReach; uniform vec3 uFogC;
float haze(float z){ return uFog*smoothstep(uDist-uReach*.55,uDist+uReach*1.25,z); }
`
// A small studio around everything: a soft window above, a strip light at the side and the colour of the surroundings.
const studio = /* glsl */ `
uniform vec3 uAmb, uKey; uniform float uLight, uReflect; uniform int uMat;
vec3 studio(vec3 d){
  float w=smoothstep(.80,.95,dot(d,normalize(vec3(-.42,.70,.58)))), s=smoothstep(.13,.02,abs(d.x-.74))*smoothstep(-.6,.1,d.y);
  return mix(vec3(.02,.025,.04)+uAmb*.08,uAmb*.42+.07,smoothstep(-.7,.95,d.y))+vec3(1.,.98,.95)*w*1.3+mix(uAmb,vec3(1.),.5)*s*.75;
}
vec3 finish(vec3 c, vec3 n, float shade){
  float nl=dot(n,uKey), f=1.-max(n.z,0.); f=f*f*f; vec3 r=reflect(vec3(0.,0.,-1.),n), e=studio(r)*uReflect; float sp=pow(max(dot(r,uKey),0.),44.);
  if(uMat==0) return c*(.26+.86*max(nl*.62+.38,0.)*shade)*uLight+c*f*.55+uAmb*f*.12+sp*.14*shade;
  if(uMat==1){ float in_=clamp(.5-dot(n,uKey)*.62,0.,1.); return c*(.20+.95*in_*in_+.75*f)*uLight*(.55+.45*shade)+e*(.16+.95*f)+sp*shade; }
  if(uMat==2) return (c*(.10+.34*max(nl,0.)*shade)+mix(c,vec3(1.),.22)*e*1.15)*uLight+c*f*.35+mix(c,vec3(1.),.5)*sp*.9*shade;
  float z=max(n.z,0.); return c*(.42+.95*z*z)*(.7+.3*uLight);
}
`
const nodeHead = /* glsl */ `
precision highp float; precision highp int;
${place}${fog}
uniform float uSize, uPx, uCrowd, uSel, uHover, uMirror, uFloor; uniform float uHalo, uGlow, uDense, uSpikes;
attribute float aI;
varying vec3 vC, vFx; varying float vA, vR, vK, vShade, vHaze, vSeed, vBad;
float body(out vec4 col, out vec4 d, out vec4 mv, out float on){
  ivec2 c=at(aI); col=texelFetch(uC,c,0); d=texelFetch(uD,c,0); vec3 p=where(aI); vShade=texelFetch(uA,c,0).w; vSeed=texelFetch(uB,c,0).w; col.rgb=rich(col.rgb,p,vSeed);
  vA=1.; if(uMirror>0.){ p.y=2.*uFloor-p.y; vA=uMirror*exp(-(uFloor-p.y)*1.25)*step(p.y,uFloor); }
  mv=lens(modelViewMatrix*vec4(p,1.),false,vA); gl_Position=projectionMatrix*mv;
  float born=clamp((uClock-d.y)/.9,0.,1.), pop=born<1.?smoothstep(0.,.4,born)*(1.+1.6*sin(born*3.1416)*(1.-born)):1.;
  vFx=vec3(clamp((d.w-uClock)/1.4,0.,1.),float(abs(aI-uSel)<.5),float(abs(aI-uHover)<.5)); vBad=step(d.x,0.);
  on=step(d.z,uUntil)*step(.004,col.a)*step(.001,born); vHaze=haze(-mv.z);
  float r=abs(d.x)*uSize*uCrowd*mix(.55,1.,col.a)*(pop+vFx.x*.45+vFx.y*.35+vFx.z*.25)*uPx/max(.05,-mv.z);
  return r>30.?30.+(r-30.)*.55:r;
}
`
export const nodeVert = /* glsl */ `
${nodeHead}
uniform float uDrawn;
void main(){
  vec4 col,d,mv; float on, r=body(col,d,mv,on);
  if(abs(d.x)>.1){ r*=.2; col.rgb=mix(col.rgb,vec3(1.),.85); } // the sun: a small white core inside its glow
  if(uDrawn>0.&&vFx.y+vFx.z<.5) r*=.4; // on a drawn ring the dots stay small until you point at them
  if(r<1.){ vA*=max(.35,r); r=1.; }
  vC=col.rgb*mix(.30,1.,col.a); vR=r; float s=r*2.3+2.; vK=s*.5/r; gl_PointSize=s;
  if(on<.5||vA<.02) gl_Position=vec4(2.,2.,2.,1.);
}`
export const nodeFrag = /* glsl */ `
precision highp float; precision highp int;
${studio}
uniform vec3 uFogC; uniform int uShape;
varying vec3 vC, vFx; varying float vA, vR, vK, vShade, vHaze, vSeed, vBad;
void main(){
  vec2 p=(gl_PointCoord*2.-1.)*vec2(1.,-1.)*vK; float d=length(p), cov; vec3 n=vec3(0.,0.,1.), c=vC;
  if(uShape==0){ n=vec3(p,sqrt(max(0.,1.-d*d))); cov=(1.-d)*vR+.5; }
  else if(uShape==1){ // a cut gem: six sides, each split in two, around a flat table
    float t=vSeed*.8, a=atan(p.y,p.x)+t, k=floor(a/1.0472+.5)*1.0472, side=sign(a-k); vec2 u=vec2(cos(k-t),sin(k-t)); float e=dot(p,u);
    cov=(.93-e)*vR+.5; n=e<.46?normalize(vec3(.10,.16,1.)):normalize(vec3(u*.78+vec2(-u.y,u.x)*side*.34,e<.72?.72:.34)); }
  else if(uShape==2){ // a real box, turned with the camera
    mat3 M=transpose(mat3(viewMatrix)); vec3 ro=M*vec3(p,3.), rd=M*vec3(0.,0.,-1.)+1e-4, m=1./rd, q=m*ro, k=abs(m)*.60, a=-q-k, b=-q+k;
    float near=max(max(a.x,a.y),a.z), far=min(min(b.x,b.y),b.z); cov=(far-near)*vR*.8; n=mat3(viewMatrix)*(-sign(rd)*step(a.yzx,a.xyz)*step(a.zxy,a.xyz)); }
  else if(uShape==3) cov=(.92-d)*vR+.5;
  else cov=max((.17-abs(d-.80))*vR+.5,(.36-d)*vR+.5);
  float al=clamp(cov,0.,1.)*vA; if(al<.03) discard;
  if(uShape<3) c=finish(vC,n,mix(1.,vShade,uMat==3?.45:.72)); else if(uShape==3) c=mix(vC*.92,min(vC*1.25+.1,1.),smoothstep(.62,.86,d));
  c=mix(c,vC*.6+.7,vFx.x*.55); c+=(vC*.35+.12)*max(vFx.y,vFx.z*.7);
  gl_FragColor=vec4(mix(c,uFogC,vHaze*(1.-max(vFx.y,vFx.z))),al);
}`
export const haloVert = /* glsl */ `
${nodeHead}
void main(){
  vec4 col,d,mv; float on, r=body(col,d,mv,on); float hot=max(vFx.x,max(vFx.y,vFx.z)), a=uHalo*uGlow*uDense*col.a*col.a*min(1.,r*.7);
  r=max(r,1.); float big=smoothstep(.021,.036,abs(d.x)), k=uHalo>0.?4.6+uSpikes*big*9.:2.6; k=max(k,2.6+5.*vFx.x+2.4*vFx.y);
  if(abs(d.x)>.1){ k=11.; a=1.6*uGlow+.4; } // the sun
  vC=col.rgb; vA*=a; vR=r*k; vK=k; vShade=big; gl_PointSize=min(r*k*2.,abs(d.x)>.1?900.:420.); vHaze*=1.-hot;
  if(on<.5||(a<.004&&hot<.01&&vBad*step(.3,col.a)<.5)) gl_Position=vec4(2.,2.,2.,1.);
  if(vBad>.5) vBad=step(.3,col.a);
}`
export const haloFrag = /* glsl */ `
precision highp float;
uniform float uTime, uSpikes; uniform vec3 uFam[6];
varying vec3 vC, vFx; varying float vA, vR, vK, vShade, vHaze, vSeed, vBad;
float ring(float d, float r, float w){ return smoothstep(w+1.2/vR,w,abs(d-r)); }
void main(){
  vec2 p=gl_PointCoord*2.-1.; float d=length(p); if(d>1.) discard; float b=1./vK, edge=1.-d, x=max(0.,d-b*.7)/(1.-b*.7);
  float g=exp(-x*5.2)*edge*.62*vA;
  if(uSpikes>0.){ vec2 q=abs(p); g+=uSpikes*vShade*vA*edge*edge*(exp(-q.x*90.)*exp(-q.y*3.4)+exp(-q.y*90.)*exp(-q.x*3.4))*.8; }
  vec3 c=vC*g+vC*vFx.x*exp(-x*3.4)*edge*1.5;
  c+=(vC*.8+.35)*vFx.y*(ring(d,b*1.75+.012*sin(uTime*2.),b*.07)+exp(-x*3.)*edge*.35)+(vC*.6+.3)*vFx.z*(1.-vFx.y)*ring(d,b*1.6,b*.04);
  c+=uFam[5]*vBad*ring(d,b*1.5,b*.09)*.85;
  gl_FragColor=vec4(c*(1.-vHaze*.85),0.);
}`
const route = /* glsl */ `
uniform float uCurve; uniform int uLink;
// Connections to the spine. "strand" holds how far down the cord each end sits (0: in the brain), see strand() in universe.ts.
uniform vec3 uCord[13]; uniform float uThread;
vec3 cordAt(float k){ k=clamp(k,0.,12.); int i=int(min(k,11.)); return mix(uCord[i],uCord[i+1],k-float(i)); }
vec3 curve(vec3 a, vec3 q, vec3 b, float t){ return mix(mix(a,q,t),mix(q,b,t),t); }
// From the brain into the brainstem, down the cord in a bundle, and out at the right vertebra like a nerve.
vec3 nerve(vec3 a, vec3 b, float t, float seed, float strand){
  float ka=floor(strand/256.)/20., kb=mod(strand,256.)/20.; if(ka>kb){ vec3 c=a; a=b; b=c; float k=ka; ka=kb; kb=k; t=1.-t; }
  float s=seed*6.283, w=.006+.020*fract(seed*17.); vec3 o=w*vec3(cos(s),0.,sin(s)), top=cordAt(ka)+o, low=cordAt(kb-.35)+o, up=uCord[0]-uCord[1];
  if(t<.42) return curve(a,ka<.5?uCord[0]+up*2.2+o*6.:cordAt(ka-.35)+o,top,t/.42);
  if(t<.80) return cordAt(mix(ka,kb-.35,(t-.42)/.38))+o;
  return curve(low,cordAt(kb+.1)+o,b,(t-.80)/.20);
}
vec3 route(vec3 a, vec3 b, float t, float seed, float strand){
  if(strand>0.&&uThread>.99) return nerve(a,b,t,seed,strand);
  if(uLink==4){ vec3 x=seed<.34?vec3(1.,0.,0.):seed<.67?vec3(0.,1.,0.):vec3(0.,0.,1.); float s=t*3.; // along one axis after another
    return a+(b-a)*(x*clamp(s,0.,1.)+x.zxy*clamp(s-1.,0.,1.)+x.yzx*clamp(s-2.,0.,1.)); }
  vec3 m=(a+b)*.5; float l=length(b-a); vec3 side=normalize(cross(b-a,vec3(.31,.94,.13))+1e-4);
  if(uCurve>3.5) return curve(a,m+vec3(0.,l*.92,0.),b,t); // an arch over the line
  if(uCurve>2.) return curve(a,m*.06,b,t); // through the middle of the circle
  vec3 q=m*(1.-uCurve*.34*smoothstep(.1,1.2,l))+side*l*uCurve*.24*(seed-.5), p=curve(a,q,b,t); return strand>0.&&uThread>0.?mix(p,nerve(a,b,t,seed,strand),uThread):p;
}
`
export const edgeVert = /* glsl */ `
precision highp float; precision highp int;
${place}${fog}${route}
uniform float uLinks, uSel, uHover, uEven, uWide, uPx, uTint, uFamOn, uFar, uBeam, uDrawn; uniform vec2 uRes; uniform vec3 uFam[6];
attribute vec2 aT; attribute vec4 iE, iF; // aT: along, across; iE: a, b, kind, weight; iF: born, seed, family
varying vec3 vC; varying float vA, vT, vKind, vL, vB, vX, vW, vHot;
vec4 clip(vec3 p){ vec4 c=projectionMatrix*modelViewMatrix*vec4(p,1.); c.w=max(c.w,.02); return c; }
void main(){
  vec3 a=where(iE.x), b=where(iE.y); vec4 ca=texelFetch(uC,at(iE.x),0), cb=texelFetch(uC,at(iE.y),0); ca.rgb=rich(ca.rgb,a,.5); cb.rgb=rich(cb.rgb,b,.5);
  if(iE.x==iE.y){ float h=iF.y*6.283, y=fract(iF.y*7.)*2.-1.; b=a+vec3(cos(h)*sqrt(1.-y*y),y,uFlat>.5?0.:sin(h)*sqrt(1.-y*y))*.075; } // a link that leads nowhere
  float inc=float(abs(iE.x-uSel)<.5||abs(iE.y-uSel)<.5), hov=float(abs(iE.x-uHover)<.5||abs(iE.y-uHover)<.5); vHot=max(inc,hov);
  float shown=step(max(texelFetch(uD,at(iE.x),0).z,texelFetch(uD,at(iE.y),0).z),uUntil), dim=min(ca.a,cb.a), fam=iF.z, k=iE.z;
  // Written links and confirmed connections stand out; structure and guesses stay quiet.
  float base=k<.5?.26:k<1.5?.80:k<2.5?.46:k<3.5?.40:k<4.5?.34:k<5.5?.26+iE.w*.40:k<6.5?.28:k<7.5?.30:k<8.5?1.:k<9.5?.90:.85;
  if(fam>3.5) base=max(base,.75);
  float pick=uFamOn<-.5?1.:abs(uFamOn-fam)<.5?2.2:.05;
  vB=clamp((uClock-iF.x)/1.5,0.,1.);
  if(uDrawn>0.) base=0.; // the ribbons already show these, single links only appear for the chosen document
  vA=shown*pick*(base*uLinks*uEven*dim*dim*(k<.5?uBeam:exp(-length(b-a)*uFar))+inc*.85+hov*.5*(1.-inc));
  vec4 A=clip(a), B=clip(b); vec2 na=A.xy/A.w, nb=B.xy/B.w;
  if(vA<.004||min(na.x,nb.x)>1.3||max(na.x,nb.x)<-1.3||min(na.y,nb.y)>1.3||max(na.y,nb.y)<-1.3){ gl_Position=vec4(2.,2.,2.,1.); return; } // off screen: no work for the rest of the pipeline
  float t=aT.x; vec3 p=route(a,b,t,iF.y,iF.w); vec4 c=clip(p), c0=clip(route(a,b,max(0.,t-.02),iF.y,iF.w)), c1=clip(route(a,b,min(1.,t+.02),iF.y,iF.w));
  if(iF.w>0.){ float down=floor(iF.w/256.)>mod(iF.w,256.)?1.-t:t; vA*=mix(1.,mix(1.,.11,smoothstep(.22,.42,down)*(1.-smoothstep(.80,.95,down))),uThread*(1.-vHot)); } // hundreds share the cord
  vec2 dir=(c1.xy/c1.w-c0.xy/c0.w)*uRes; dir=length(dir)>1e-5?normalize(dir):vec2(1.,0.); float z=c.w;
  float w=uWide*(.45+.95*min(1.,iE.w)+(fam>3.5?.3:0.)+(k>.5&&k<1.5||k>7.5?.35:0.)); 
  float px=uLink==3?w*.85*uRes.y/1000.:w*uPx*.0021/z; if(uLink==0) px*=.75+1.5*pow(abs(t*2.-1.),4.); // fibres widen where they meet the cell
  px*=1.+vHot*.7; if(px<.55){ vA*=max(.25,px/.55); px=.55; } px=min(px,9.);
  vW=px; float reach=uLink==2?px*3.+1.:px*1.35+1.; vX=aT.y*reach; c.xy+=vec2(-dir.y,dir.x)*aT.y*reach*2./uRes*c.w; c.z+=.0006*c.w; gl_Position=c;
  vec3 mixed=mix(ca.rgb,cb.rgb,t); vC=fam>4.5?uFam[5]:mix(uFam[int(fam+.5)],mixed,fam>3.5?0.:uTint); vC=mix(vC,vec3(1.),inc*.18); vA*=1.-haze(z)*(1.-vHot)*.88; vT=t; vKind=iE.x==iE.y?1.:k; vL=length(b-a);
}`
export const edgeFrag = /* glsl */ `
precision highp float; precision highp int;
uniform float uTime, uSolid; uniform int uLink;
varying vec3 vC; varying float vA, vT, vKind, vL, vB, vX, vW, vHot;
void main(){
  float a=vA, u=vT*vL*26., x=abs(vX);
  if(vKind>9.5) a*=step(.5,fract(u*1.1-uTime*.35));               // AI suggestion: moving dashes until you decide
  else if(vKind>4.5&&vKind<5.5) a*=smoothstep(.36,.5,abs(fract(u*1.6)-.5)*2.);  // similar text: dots
  else if(vKind>2.5&&vKind<3.5) a*=step(.3,fract(u*.8));           // shared tag: dashes
  else if(vKind>1.5&&vKind<2.5) a*=step(.22,fract(u*.45));         // mention: long dashes
  float line=clamp(vW-x+.5,0.,1.), soft=exp(-x*x/(vW*vW)*1.7), s;
  if(uLink==2) s=line*.75+exp(-x/vW*1.1)*.38; else if(uLink>2) s=line; else s=soft;
  float head=(1.-vB)*smoothstep(.10,.0,abs(vT-vB)); a*=step(vT,vB*1.05+.001); // a new link draws itself
  a*=s; head*=soft; if(a+head<.004) discard;
  vec3 c=vC; if(uLink==0) c=mix(vC,vec3(1.),.28*pow(soft,3.)*vHot+.10*soft);
  gl_FragColor=vec4(c*a+head*(vC+.5),clamp(a*uSolid,0.,1.));
}`
export const pulseVert = /* glsl */ `
precision highp float; precision highp int;
${place}${route}
uniform float uPx, uPulse;
attribute vec4 iP, iC; attribute vec3 iS; // iP: a, b, start, duration; iC: colour, size; iS: seed, lag, strand
varying vec3 vC; varying float vA;
void main(){
  float t=(uClock-iP.z-iS.y)/iP.w; vA=0.; vC=iC.rgb; gl_Position=vec4(2.,2.,2.,1.); gl_PointSize=0.; if(t<0.||t>1.) return;
  float e=t*t*(3.-2.*t); vec4 mv=modelViewMatrix*vec4(route(where(iP.x),where(iP.y),e,iS.x,iS.z),1.);
  gl_Position=projectionMatrix*mv; vA=sin(t*3.1416); gl_PointSize=clamp(iC.w*uPulse*uPx/max(.05,-mv.z),2.,64.);
}`
export const pulseFrag = /* glsl */ `
precision highp float; varying vec3 vC; varying float vA; uniform float uPGlow;
void main(){ float d=length(gl_PointCoord*2.-1.); if(d>1.) discard; gl_FragColor=vec4((vC*exp(-d*d*4.)*uPGlow+vec3(1.)*smoothstep(.30,.05,d))*vA,0.); }`
/** A light that flies along a connection with a tail behind it. */
export const cometVert = /* glsl */ `
precision highp float; precision highp int;
${place}${route}
uniform float uPx; uniform vec2 uRes;
attribute vec2 aT; attribute vec4 iP, iQ; // aT: along the tail (above 1: in front of the head), across; iP: a, b, start, duration; iQ: seed, strand, length of the tail, size
varying vec3 vC; varying vec2 vD; varying float vA, vT, vX, vW;
vec4 clip(vec3 p){ vec4 c=projectionMatrix*modelViewMatrix*vec4(p,1.); c.w=max(c.w,.02); return c; }
void main(){
  gl_Position=vec4(2.,2.,2.,1.); vA=0.; float e=(uClock-iP.z)/iP.w; if(e<0.||e>1.) return;
  if(max(texelFetch(uD,at(iP.x),0).z,texelFetch(uD,at(iP.y),0).z)>uUntil) return;
  vec4 ca=texelFetch(uC,at(iP.x),0), cb=texelFetch(uC,at(iP.y),0); vec3 a=where(iP.x), b=where(iP.y);
  float s=mix(e,e*e*(3.-2.*e),.6)*(1.+iQ.z), head=min(s,1.), t=clamp(s-iQ.z*(1.-min(aT.x,1.)),0.,1.);
  vec4 H=clip(route(a,b,head,iQ.x,iQ.y)), c=clip(route(a,b,t,iQ.x,iQ.y)), c0=clip(route(a,b,max(0.,t-.015),iQ.x,iQ.y)), c1=clip(route(a,b,min(1.,t+.015),iQ.x,iQ.y));
  vec2 dir=(c1.xy/c1.w-c0.xy/c0.w)*uRes; dir=length(dir)>1e-5?normalize(dir):vec2(1.,0.);
  vW=clamp(iQ.w*uPx/H.w,uRes.y*.0030,uRes.y*.0090); float reach=vW*5.+1.; vec2 off=vec2(-dir.y,dir.x)*aT.y*reach+dir*max(0.,aT.x-1.)*reach;
  c.xy+=off*2./uRes*c.w; vD=(c.xy/c.w-H.xy/H.w)*uRes*.5; vX=aT.y*reach; vT=min(aT.x,1.);
  vec3 k=mix(ca.rgb,cb.rgb,head); vC=k/max(.25,max(k.r,max(k.g,k.b)));
  vA=pow(min(ca.a,cb.a),3.)*smoothstep(0.,.06,e)*(1.-smoothstep(.90,1.,e)); gl_Position=c;
}`
export const cometFrag = /* glsl */ `
precision highp float; varying vec3 vC; varying vec2 vD; varying float vA, vT, vX, vW;
void main(){
  float d=length(vD)/vW, w=.30+.70*vT, tail=exp(-pow(vX/(vW*w*.62),2.))*vT*vT;
  vec3 c=vC*tail*.95+mix(vC,vec3(1.),.75)*exp(-d*d*1.5)*1.7+vC*exp(-d*1.15)*.42*smoothstep(5.,3.,d);
  gl_FragColor=vec4(c*vA,0.);
}`
/** A document that was removed: a ring that opens and fades where it was. */
export const ghostVert = /* glsl */ `
precision highp float; attribute vec4 iG; uniform float uClock, uPx; varying vec3 vC; varying float vA;
void main(){ float t=(uClock-iG.w)/1.3; vC=iG.rgb; vA=(1.-t)*(1.-t); vec4 mv=modelViewMatrix*vec4(position,1.); gl_Position=t<0.||t>1.?vec4(2.,2.,2.,1.):projectionMatrix*mv; gl_PointSize=clamp((.03+t*.11)*uPx/max(.05,-mv.z),3.,90.); }`
export const ghostFrag = /* glsl */ `
precision highp float; varying vec3 vC; varying float vA; void main(){ float d=length(gl_PointCoord*2.-1.); gl_FragColor=vec4(vC*vA*(smoothstep(.12,.0,abs(d-.8))*.7+exp(-d*d*7.)*vA),0.); }`

// ---- structure around the nodes -----------------------------------------------------------------------------------
/** Specks around a document. */
export const grainVert = /* glsl */ `
precision highp float; precision highp int;
${place}${fog}
uniform float uPx, uSize, uSel, uHover, uShell, uGrow, uBody, uSoft; uniform vec2 uFlow; uniform vec3 uEye; attribute float aI; varying vec3 vC;
// Light on a cloud of dust as if it had a surface: a bright edge, a lit side, and the back in shade. The lamp wanders slowly around it.
float solid(vec3 p, float z){
  float near=mix(1.18,.62,smoothstep(-1.1,1.1,z-uDist)); if(uBody<=0.) return near;
  if(p.y<-.72) return near*(.85+.75*max(dot(normalize(vec3(p.x*1.3,.15,-.8)),normalize(vec3(sin(uTime*.11-2.2),.35,-.7))),0.))*1.25; // the back
  vec3 n=normalize(vec3(p.x,(p.y-.42)*1.25,p.z)), v=normalize(uEye-p), l=normalize(vec3(sin(uTime*.11-.9),.85,cos(uTime*.11-.9))); float f=dot(n,v), e=1.-abs(f);
  return mix(near,(.34+.55*max(dot(n,l),0.)+1.55*e*e*e)*(f<0.?.42:1.)+.10,uBody);
}
void main(){
  float s=fract(sin(dot(position,vec3(127.1,311.7,74.7)))*43758.5), g=clamp(uGrow*1.7-s*.7,0.,1.); g=1.-pow(1.-g,3.); // specks leave their document one after another and settle
  ivec2 c=at(aI); vec4 col=texelFetch(uC,c,0), d=texelFetch(uD,c,0), mv; float seen=1.; vec3 p=where(aI)+(uTurn>0.?turn(position*g,texelFetch(uE,c,0).w):position*g);
  if(uHole>0.){ // dust circles, sinks inwards, glows up and is gone; new dust takes its place at the rim
    p=texelFetch(uB,c,0).xyz+position*g; float y=dot(p,AXIS), k=uHole/.56; vec3 f=p-AXIS*y; float r0=max(length(f),.01), r=k*.70+mod(r0-k*.70-uOrbit*.012*(.4+s)*k,k*1.42);
    p=orbit(f/r0*r+AXIS*y*(r/k-.4)*.8); seen=smoothstep(k*.70,k*.82,r)*(1.-smoothstep(k*1.75,k*2.1,r))*(.16+.5*exp(-(r/k-.70)*3.2));
  }
  if(uFlow.x>0.){ // light that spirals into the portal (1) or rises from behind the horizon (2, whose middle is at height uFlow.y)
    vec3 o=where(aI); bool up=uFlow.x>1.5||uFlat>.5; vec2 n=up?vec2(o.x,o.y-uFlow.y):vec2(o.x,-o.z); float R=length(n)*.845, th=atan(n.y,n.x), e=fract(sin(dot(position.zxy,vec3(269.5,183.3,91.7))+aI)*24634.6), q=fract(fract(sin(dot(position,vec3(41.3,289.1,157.9))+aI*1.7)*9631.3)+uTime*.014*(.6+.8*e)), r, sink=0.;
    if(uFlow.x<1.5){ r=R*sqrt(1.-q); th+=2.3*pow(q,1.4)+.06*sin(r*10.-uTime*.5)+(e-.5)*.05*(1.+4.*q); sink=-.42*R*q*q*q; seen=smoothstep(0.,.03,q)*smoothstep(1.,.95,q)*(.34+.30*sin(th*7.-r*5.)*sin(th*7.-r*5.)+1.8*pow(q,5.)); }
    else { r=R*sqrt(q); th+=(e-.5)*.03; seen=smoothstep(0.,.02,q)*smoothstep(1.,.90,q)*(.30+.55*pow(.5+.5*sin(th*26.+sin(uTime*.12+th*5.)*2.),2.)+1.6*exp(-r/R*4.)); }
    r*=g; p=up?vec3(cos(th)*r,uFlow.y*step(1.5,uFlow.x)+sin(th)*r,sink):vec3(cos(th)*r,sink,-sin(th)*r); if(uFlow.x>1.5) p.y=max(p.y,uFlow.y);
  }
  mv=lens(modelViewMatrix*vec4(p,1.),s>.80,seen); gl_Position=projectionMatrix*mv;
  float r=.0125*uSize*(.6+.8*s)*uPx/max(.05,-mv.z), hot=max(float(abs(aI-uSel)<.5),float(abs(aI-uHover)<.5)), z=haze(-mv.z);
  float a=col.a*col.a*uShell*(.85+1.7*s*s)*(1.+.30*sin(uTime*(.7+s*1.6)+s*97.))*mix(mix(.45,.20,uBody),1.15,texelFetch(uA,c,0).w)*uSoft*solid(p,-mv.z)*(1.-z*.85)*seen*(1.+.85*pow(max(0.,sin(dot(p,vec3(.62,.70,.35))*1.5-uTime*.38)),14.))*(1.+1.4*sin(g*3.1416))+hot*.8; if(r<1.){ a*=max(.4,r); r=1.; }
  vC=rich(col.rgb,p,s)*a; gl_PointSize=min(r*(1.+hot*.6),5.)*1.5; if(d.z>uUntil||uClock<d.y||a<.01) gl_Position=vec4(2.,2.,2.,1.);
}`
export const grainFrag = /* glsl */ `precision highp float; varying vec3 vC; void main(){ float d=length(gl_PointCoord*2.-1.); gl_FragColor=vec4(vC*smoothstep(1.,.45,d),0.); }`
/** The gas around a black hole. Every ray of light is followed step by step along the path gravity gives it (Schwarzschild), so the far side of the disc shows above and below the shadow. */
export const holeVert = /* glsl */ `uniform float uSize0; uniform vec3 uRight, uUp; varying vec3 vP; void main(){ vP=(uRight*position.x+uUp*position.y)*uSize0*5.2; gl_Position=projectionMatrix*viewMatrix*vec4(vP,1.); }`
export const holeFrag = /* glsl */ `
precision highp float; precision highp int;
${noise}
uniform float uShell, uSize0, uOrbit, uSteps, uTintOwn; uniform vec3 uEye, uHot, uCool; varying vec3 vP;
const vec3 AXIS=vec3(-.09983,.99500,0.);
// Streaks of gas. Two copies that wind up and fade in turn, so the disc can circle forever without smearing out.
float gas(vec3 x, float r){
  vec3 e=normalize(cross(AXIS,vec3(0.,0.,1.))), f=cross(AXIS,e); float a=atan(dot(x,f),dot(x,e)), w=pow(2.598/r,1.5), n=0.;
  for(int k=0;k<2;k++){
    float t=uOrbit/14.+float(k)*.5, c=floor(t), g=a-w*14.*(t-c)-c*2.4, q=r+.20*n3(vec3(cos(g)*3.,sin(g)*3.,r*1.3+c));
    float o=.50*n3(vec3(cos(g)*2.2,sin(g)*2.2,q*2.6+c*7.))+.30*n3(vec3(cos(g)*5.,sin(g)*5.,q*8.))+.20*n3(vec3(cos(g)*9.,sin(g)*9.,q*21.)); n+=(1.-abs(2.*(t-c)-1.))*o;
  }
  // Hot clumps, each with a tail, on orbits of their own.
  for(int k=0;k<6;k++){ float i=float(k), R=3.5+i*.72, g=mod(uOrbit*pow(2.598/R,1.5)+i*2.4-a,6.2832); n+=(.46-.04*i)*exp(-g*(1.1+.3*i))*smoothstep(6.2832,6.05,g)*exp(-pow((r-R)*3.4,2.)); }
  return n;
}
// The colour of something this hot, from a dull red glow to blue-white.
vec3 heat(float t){ return clamp(vec3(1.35*smoothstep(-.1,.45,t),1.15*smoothstep(.12,.85,t)+.05*t,1.25*smoothstep(.38,1.15,t)),0.,1.3); }
void main(){
  float S=uSize0/2.598; vec3 ro=uEye/S, v=normalize(vP-uEye); float b=dot(ro,v), h=b*b-dot(ro,ro)+132.; if(h<0.) discard;
  float j=h3(vec3(gl_FragCoord.xy,1.)); vec3 p=ro+v*max(0.,-b-sqrt(h)); vec3 m=cross(p,v); float L=dot(m,m), T=1., caught=0., side=dot(p,AXIS); vec3 col=vec3(0.);
  for(int i=0;i<110;i++){
    if(float(i)>uSteps) break;
    float r=length(p); if(r<1.03){ caught=1.; break; } if(r>11.6&&dot(p,v)>0.) break;
    float d=clamp(.15*(r-.75),.05,1.5)*(i==0?j:1.); v-=1.5*L*p/(r*r*r*r*r)*d; vec3 q=p+v*d; float s=dot(q,AXIS);
    col+=T*mix(heat(.75),uHot,.5)*exp(-abs(side)*2.6)*smoothstep(2.4,3.6,r)*exp(-r*.40)*d*.10; // thin gas above and below the disc
    if(side*s<0.){
      vec3 x=mix(p,q,side/(side-s)); float R=length(x);
      if(R>2.9&&R<9.6){
        float k=(R-3.)/6.4, n=gas(x,R), dens=smoothstep(2.9,3.4,R)*(1.-smoothstep(4.8,9.6,R))*(.05+2.6*n*n*n+.45*n*n);
        float V=min(.60,.84/sqrt(R)), g=sqrt(1.-V*V)/(1.-V*dot(normalize(cross(AXIS,x)),-normalize(v)))*sqrt(1.-1.5/R); // the side that comes towards you is brighter and bluer, light that climbs out of the hole is redder
        float t=(1.06-.80*sqrt(max(k,0.))+.22*(n-.5))*mix(1.,g,.75); vec3 c=mix(heat(t),mix(uCool,mix(uHot,vec3(1.),smoothstep(.75,1.15,t)),smoothstep(.1,.75,t)),uTintOwn);
        float a=clamp(dens*1.05,0.,.92); col+=T*c*dens*g*g*g*1.35; T*=1.-a;
      }
    }
    p=q; side=s;
  }
  float on=clamp(uShell*1.5,0.,1.); gl_FragColor=vec4(col,1.-T*(1.-caught))*on;
}`
/** What fills a portal (a whirlpool of light) or a sunrise (rays from the horizon). Its colours are those of the ring around it, carried inwards. */
export const poolVert = /* glsl */ `varying vec2 vP; void main(){ vP=uv*2.-1.; gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.); }`
export const poolFrag = /* glsl */ `
precision highp float; precision highp int;
${noise}
uniform sampler2D uRing; uniform float uShell, uTime, uGrow, uHalf; varying vec2 vP;
vec3 ring(float a){ return texture2D(uRing,vec2(fract(a/6.28318),.5)).rgb; }
void main(){
  float r=length(vP), a=atan(vP.y,vP.x), t=uTime, open=1.-pow(1.-uGrow,3.); if(r>1.||uHalf>.5&&vP.y<0.) discard;
  vec3 c; float edge=smoothstep(1.,.965,r);
  if(uHalf<.5){
    // Two copies of the whirl wind up and fade in turn, so it can turn forever without smearing out.
    float g=0., fil=0., l=log(r+.03), w=0.;
    for(int k=0;k<2;k++){
      float q=t/26.+float(k)*.5, f=fract(q), m=1.-abs(2.*f-1.), z=a+l*1.9+(f-.5)*2.2/(r+.25)+floor(q)*2.4; vec2 d=vec2(cos(z),sin(z));
      float x=fbm(vec3(d*1.7,l*2.2+t*.05)), y=fbm(vec3(d*4.2+x*1.3,l*5.+t*.09)); g+=m*(x*.55+y*.45); fil+=m*pow(1.-abs(2.*fbm(vec3(d*3.1+y*.8,l*3.4+t*.07+7.))-1.),7.); w+=m*x;
    }
    vec3 near=ring(a+(1.-r)*.9+(g-.5)*1.1), far=ring(a+l*1.9+t*.05+(w-.5)*2.4);
    c=mix(far,near,smoothstep(.25,.95,r)); float dens=.05+1.5*g*g*g+.62*fil*(.4+g);
    float core=exp(-r*r*46.), glow=exp(-r*4.6), arms=pow(.5+.5*sin(a*3.+l*5.4+t*.22+g*3.),3.);
    c=c*c*dens*(1.10+1.3*glow)*(.55+.75*arms)+c*.14*smoothstep(.72,1.,r)+mix(c,vec3(1.),.45)*glow*.34*(.5+g)+mix(vec3(1.),c,.22)*core*(1.15+.12*sin(t*.8));
    c*=1.-.8*smoothstep(.10,.075,r)*smoothstep(.0,.075,r)*.5; edge*=smoothstep(open*1.05,open*1.05-.12,r);
  } else {
    float far=.5+.5*sin(t*.10), ray=fbm(vec3(cos(a)*7.,sin(a)*7.,t*.05)), fine=fbm(vec3(cos(a)*30.,sin(a)*30.,t*.09+3.)), mist=fbm(vec3(vP*3.2+vec2(0.,-t*.05),t*.03));
    vec3 k=ring(a+(mist-.5)*.10); float beam=pow(ray,2.)*1.9+pow(fine,3.)*1.5, y=vP.y;
    c=k*k*(beam*(.10+1.05*exp(-r*2.1))+.03+.34*mist*mist*mist)+k*.12*smoothstep(.7,1.,r);
    float rings=pow(.5+.5*sin(r*26.-t*.55),14.)*exp(-r*1.6); c+=k*rings*.16;
    float sun=smoothstep(.175,.165,r), halo=exp(-max(r-.17,0.)*6.5); c=mix(c,mix(vec3(1.,.93,.80),k,.18+.5*r/.17)*(1.25-.55*pow(r/.17,3.)+.25*(mist-.5)),sun); c+=mix(vec3(1.,.86,.66),k,.5)*halo*(1.-sun)*(.62+.08*far);
    c+=mix(vec3(1.),k,.6)*exp(-y*46.)*.30*(1.-r*.75); edge*=smoothstep(open*1.05,open*1.05-.12,r);
  }
  gl_FragColor=vec4(c*edge*uShell*1.15,0.);
}`
/** Glass spheres around clusters. */
export const bubbleVert = /* glsl */ `
attribute vec4 iS; attribute vec3 iC; varying vec3 vN, vV, vTint; varying float vHaze;
${fog}
void main(){ vec4 mv=modelViewMatrix*vec4(position*iS.w+iS.xyz,1.); vV=-mv.xyz; vN=normalMatrix*position; vTint=iC; vHaze=haze(-mv.z); gl_Position=projectionMatrix*mv; }`
export const bubbleFrag = /* glsl */ `
precision highp float; precision highp int;
${studio}
uniform float uShell; varying vec3 vN, vV, vTint; varying float vHaze;
void main(){
  vec3 v=normalize(vV), n=normalize(vN); float side=sign(dot(n,v)); n*=side; // not gl_FrontFacing: three.js turns that around for the inner side
   float f=1.-clamp(dot(n,v),0.,1.), rim=pow(f,3.2); vec3 r=reflect(-v,n); float sp=pow(max(dot(r,uKey),0.),90.);
  vec3 c=vTint*vTint*(.006+rim*.62)+studio(r)*uReflect*(.010+rim*.40)+vec3(1.)*sp*.55*uReflect; if(side<0.) c*=.42;
  float near=smoothstep(.2,1.,length(vV))*uShell*(1.-vHaze*.7); gl_FragColor=vec4(c*near,(rim*.30+.02)*near);
}`
/** Clouds of gas and dust. One soft texture, turned and tinted. */
export const cloudVert = /* glsl */ `
attribute vec4 iS; attribute vec4 iC; attribute vec2 iR; uniform vec2 uRes; varying vec2 vU, vT; varying vec3 vTint; varying float vA; uniform float uTime;
${fog}
void main(){ vec4 mv=modelViewMatrix*vec4(iS.xyz,1.); float a=iR.x+uTime*.006*(iR.y-.5), c=cos(a), s=sin(a); vU=position.xy; vT=mat2(c,-s,s,c)*position.xy*.5+.5; vT=vT*.6+iR.y*.4; vTint=iC.rgb;
  vA=iC.a*smoothstep(.15,1.3,-mv.z)*(1.-haze(-mv.z)*.6); mv.xy+=position.xy*iS.w; gl_Position=projectionMatrix*mv; }`
export const cloudFrag = /* glsl */ `
precision highp float; uniform sampler2D uPuff; uniform float uShell; varying vec2 vU, vT; varying vec3 vTint; varying float vA;
void main(){ float d=length(vU); if(d>1.) discard; vec4 t=texture2D(uPuff,vT); float k=(1.-d)*(1.-d)*(.12+1.35*t.r*t.r)*vA*uShell; vec3 c=mix(vTint,vTint.gbr*.5+vTint*.6,t.g*.55);
  gl_FragColor=vec4(c*k,k*.25*t.b); }`
/** Straight outlines: blocks of the lattice and the axes of the plot. */
export const wireVert = /* glsl */ `attribute vec4 aL; varying vec4 vL; ${fog}
void main(){ vec4 mv=modelViewMatrix*vec4(position,1.); vL=vec4(aL.rgb,aL.a*(1.-haze(-mv.z)*.8)); gl_Position=projectionMatrix*mv; }`
export const wireFrag = /* glsl */ `precision highp float; varying vec4 vL; uniform float uShell; void main(){ gl_FragColor=vec4(vL.rgb*vL.a*uShell,0.); }`
export const floorVert = /* glsl */ `varying vec3 vP; varying float vZ; uniform float uFloor; void main(){ vP=vec3(position.x,uFloor,position.y); vec4 mv=modelViewMatrix*vec4(vP,1.); vZ=-mv.z; gl_Position=projectionMatrix*mv; }`
export const floorFrag = /* glsl */ `
precision highp float; varying vec3 vP; varying float vZ; uniform vec3 uAmb; uniform float uFloorA;
float grid(vec2 p, float s){ vec2 g=p/s, w=fwidth(g), l=abs(fract(g-.5)-.5)/max(w,1e-4); return (1.-min(min(l.x,l.y),1.))*clamp(1.-max(w.x,w.y)*2.,0.,1.); }
void main(){ float r=length(vP.xz), fade=exp(-r*r*.11); float g=grid(vP.xz,.25)*.16+grid(vP.xz,1.)*.26; gl_FragColor=vec4(uAmb*(g+.045*exp(-r*r*.5))*fade*uFloorA,.35*fade*uFloorA); }`

// ---- surroundings ------------------------------------------------------------------------------------------------
export const skyVert = /* glsl */ `varying vec2 vU; void main(){ vU=uv; gl_Position=vec4(position.xy,1.,1.); }`
export const skyFrag = /* glsl */ `
precision highp float; precision highp int; varying vec2 vU; uniform float uTime, uAspect, uBright, uContrast, uSpeed; uniform int uEnv; uniform vec3 uBg, uAmb2; uniform vec3 uRight, uUp, uFwd;
${noise}
float lines(float x, float w){ float f=abs(fract(x-.5)-.5); return smoothstep(w+fwidth(x)*1.5,w,f); }
void main(){
  vec2 p=(vU-.5)*vec2(uAspect,1.); vec3 d=normalize(uFwd+(uRight*p.x+uUp*p.y)*1.15), c; float t=uTime*uSpeed, v=smoothstep(1.15,.1,length(p));
  if(uEnv==0){ // deep space
    float band=exp(-pow(dot(d,normalize(vec3(.35,.82,-.45)))*2.6,2.)), n=fbm(d*2.4+3.), m=fbm(d*4.6-7.);
    c=mix(vec3(.010,.013,.026),vec3(.020,.027,.056),v)+vec3(.06,.12,.34)*pow(n,2.6)*.8+vec3(.20,.07,.30)*pow(m,3.2)*.8+band*(vec3(.075,.075,.115)*m*1.5-vec3(.03,.028,.03)*smoothstep(.45,.7,n));
  } else if(uEnv==1){ // neural void: faint folds of a tissue far away
    float w=fbm(d*3.+vec3(t*.010,-t*.008,0.)), l=abs(fract(w*6.+t*.008)-.5);
    c=mix(vec3(.010,.012,.020),vec3(.020,.026,.046),v)+vec3(.10,.17,.34)*smoothstep(.05,.0,l)*.20*v+vec3(.10,.07,.24)*pow(w,3.5);
  } else if(uEnv==2){ // aurora
    c=mix(vec3(.010,.020,.032),vec3(.012,.015,.036),vU.y); float az=atan(d.x,d.z);
    for(int i=0;i<3;i++){ float k=float(i), h=.16+k*.15+.30*(fbm(vec3(cos(az)*1.6+k*3.,sin(az)*1.6,t*.015+k))-.5), u=d.y-h, up=smoothstep(-.02,.03,u)*exp(-max(u,0.)*(4.6-k*.6));
      float ray=.45+.55*n3(vec3(cos(az)*26.+k*5.,sin(az)*26.,t*.07)); c+=mix(vec3(.10,.82,.56),vec3(.44,.30,.95),clamp(u*3.2+k*.22,0.,1.))*up*ray*(.30-.07*k); }
    c*=.7+.3*v;
  } else if(uEnv==3){ // nebula
    vec3 r=d*2.1; float a=fbm(r+1.5*vec3(fbm(r*1.6+t*.004),fbm(r*1.6+9.),fbm(r*1.6-5.))), b=fbm(r*2.2-4.), e=smoothstep(.40,.86,a);
    c=vec3(.013,.012,.026)+vec3(.50,.14,.36)*e*e*.62+vec3(.06,.22,.54)*pow(b,2.1)*.62+vec3(.85,.48,.24)*pow(max(0.,a*b*2.-.40),2.)*1.2; c*=mix(1.,.35,smoothstep(.52,.70,fbm(r*3.1+2.)))*(.55+.5*v);
  } else if(uEnv==4){ // snow: a winter night with a lit horizon
    float y=d.y; c=mix(vec3(.050,.070,.100),vec3(.016,.024,.042),smoothstep(-.35,.75,y))+vec3(.07,.09,.12)*exp(-abs(y+.05)*4.)+vec3(.06,.075,.10)*pow(fbm(d*vec3(2.,3.6,2.)+vec3(t*.01,0.,0.)),2.)*.8;
  } else if(uEnv==5){ // dark glass: broad reflections sliding over a polished sheet
    float a=dot(d,normalize(vec3(.80,.52,-.28))), s=0.; s+=smoothstep(.10,.0,abs(a-.30))*.55+smoothstep(.02,.0,abs(a-.46))*.5+smoothstep(.22,.0,abs(a+.42))*.35; 
    c=mix(vec3(.018,.021,.026),vec3(.034,.039,.047),vU.y)+vec3(.085,.10,.125)*s*(.4+.6*fbm(d*2.3))+vec3(.02,.024,.03)*smoothstep(.6,.0,length(p-vec2(-.4,.45)));
  } else if(uEnv==6){ // holographic grid
    c=mix(vec3(.004,.016,.024),vec3(.006,.010,.020),vU.y); float y=d.y+.10; vec2 g=d.xz/max(abs(y),.02)*(y<0.?1.5:1.1); float fade=smoothstep(.02,.34,abs(y))*exp(-abs(y)*.6);
    c+=vec3(.05,.42,.52)*(max(lines(g.x,.012),lines(g.y,.012))*.34)*fade*(y<0.?1.:.30)+vec3(.05,.34,.46)*exp(-abs(y)*26.)*.42+vec3(.02,.10,.16)*exp(-abs(y)*4.);
  } else if(uEnv==7){ c=vec3(.004);
  } else if(uEnv==8){ // scientific field: contours of a slow potential over graph paper
    float w=fbm(d*2.2+t*.003), k=lines(w*15.,.012), m=lines(w*3.,.004); vec2 s=gl_FragCoord.xy/26.; float gr=max(step(.965,fract(s.x)),step(.965,fract(s.y)));
    c=mix(vec3(.022,.034,.046),vec3(.034,.050,.068),v)+vec3(.12,.22,.30)*(k*.16+m*.16)*(.4+.6*v)+vec3(.02,.03,.038)*gr*.55;
  } else if(uEnv==9){ // soft glow: light from behind the brain, fading to near black
    float an=atan(p.y,p.x), l=length(p), ray=fbm(vec3(cos(an)*2.4,sin(an)*2.4,t*.035)), mist=fbm(d*1.9+vec3(0.,t*.006,0.)), breath=1.+.10*sin(t*.22);
    vec3 warm=mix(uAmb2,uAmb2.gbr,.28), cold=mix(uAmb2,uAmb2.brg,.28);
    c=uBg+uAmb2*(.22*exp(-l*l*4.2)*breath+.075*exp(-l*l*1.1))+mix(warm,cold,smoothstep(-.6,.6,p.x+.4*sin(t*.03)))*(.62*pow(ray,3.)*exp(-l*1.7)+.46*pow(mist,2.8)); c*=1.-.35*smoothstep(.55,1.15,l);
  } else c=uBg+uAmb2*(.06*v+.34*pow(fbm(d*2.4),2.4));
  if(uEnv<=3||uEnv==9||uEnv>9){ // now and then a shooting star far behind
    float k=floor(t/11.), f=fract(t/11.)*11./1.1; if(f<1.){ vec2 from=vec2((h3(vec3(k,1.,2.))-.5)*uAspect,.15+.32*h3(vec3(k,3.,4.))), dir=normalize(vec2(h3(vec3(k,5.,6.))-.5,-.28)), q=p-from-dir*f*.55; float a=dot(q,-dir), w=abs(dot(q,vec2(-dir.y,dir.x)));
      c+=(vec3(.75,.8,.9)+uAmb2*.4)*smoothstep(.0022,.0,w)*smoothstep(-.002,.004,a)*exp(-a*16.)*sin(f*3.1416)*.55; } }
  c=max((c-.03)*uContrast+.03,0.)*uBright; c+=(h3(vec3(gl_FragCoord.xy,fract(t)*91.))-.5)/200.; gl_FragColor=vec4(max(c,0.),1.);
}`
export const dustVert = /* glsl */ `
precision highp float; precision highp int; attribute vec4 aS; uniform float uTime, uPx, uSpeed, uMany; uniform int uFx; uniform vec3 uEye; varying float vA, vH, vD;
void main(){ // position: a random place in a cube of side 1; aS: size, phase, tint, share
  vec3 p=position; float s=aS.x, t=uTime*uSpeed; vD=0.;
  if(uFx==0){ p=normalize(p+1e-4); float a=t*.0035; p.xz=mat2(cos(a),-sin(a),sin(a),cos(a))*p.xz; p=uEye+p*24.; }
  else if(uFx==1){ p*=vec3(11.,8.,11.); p.y=mod(p.y-t*(.05+s*.13)+4.,8.)-4.; p.x+=sin(t*(.22+s*.3)+aS.y*6.28)*.22; }
  else if(uFx==2){ p*=9.; p+=.35*vec3(sin(t*.05+aS.y*40.),sin(t*.04+aS.z*50.),cos(t*.045+aS.y*60.)); }
  else { p=floor(p*18.)*.5; p.y+=0.; vD=1.; }
  vec4 mv=modelViewMatrix*vec4(p,1.); gl_Position=projectionMatrix*mv; float z=max(.2,-mv.z), one=uPx*.0011; vH=aS.z;
  if(uFx==0){ vA=(.16+.84*s*s)*(.85+.15*sin(t*(.4+aS.y)+aS.y*50.)); gl_PointSize=clamp((.55+s*s*2.5)*one,1.,5.); }
  else if(uFx==1){ vA=smoothstep(.25,1.,z)*smoothstep(9.,3.,z)*(.25+.6*s); gl_PointSize=clamp((.6+s*2.2)*uPx*.012/z,1.,16.); }
  else if(uFx==2){ vA=(.05+.20*s)*smoothstep(.4,1.4,z)*smoothstep(9.,4.,z); gl_PointSize=clamp((.35+s*3.)*uPx*.016/z,1.5,26.); }
  else { vA=.30*smoothstep(8.,3.,z)*smoothstep(.6,1.6,z); gl_PointSize=clamp(uPx*.030/z,3.,9.); }
  vA*=step(aS.w,uMany);
}`
export const dustFrag = /* glsl */ `
precision highp float; varying float vA, vH, vD; uniform vec3 uDust;
void main(){ vec2 p=gl_PointCoord*2.-1.; float d=length(p), k=vD>.5?max(step(abs(p.x),.16),step(abs(p.y),.16)):smoothstep(1.,.1,d); if(d>1.) discard; gl_FragColor=vec4(mix(uDust,vec3(1.,.86,.74),step(.82,vH)*.5)*vA*k,0.); }`

export const toneFrag = /* glsl */ `
uniform sampler2D tDiffuse; varying vec2 vUv;
void main(){ vec3 c=max(texture2D(tDiffuse,vUv).rgb,vec3(0.)); if(!(c.r+c.g+c.b<1e4)) c=vec3(0.); vec2 q=vUv-.5; c*=1.-dot(q,q)*.42; float m=max(c.r,max(c.g,c.b))+1e-5;
  float k=m<.6?m:.6+.4*(1.-exp(-(m-.6)*1.5)); vec3 h=c/m; h=mix(h,vec3(1.),smoothstep(2.5,12.,m)*.4); float l=dot(h,vec3(.3,.55,.15)); h=max(mix(vec3(l),h,1.08),0.); gl_FragColor=vec4(h*k,1.); }`
