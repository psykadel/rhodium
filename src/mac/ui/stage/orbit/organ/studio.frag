#version 120
// World-space studio cards. A turned edge picks up the softbox as the
// viewer moves, while the pores remain fixed in the wood.
uniform sampler2D grain;
uniform vec3 eye;
uniform sampler2D shadowMap;
uniform bool shadows;

float exposure(vec3 p,vec3 n){
    if(!shadows) return 1.;
    vec2 uv=vec2(.34,.525)*(p.xy+vec2(.38,.52)*p.z)+vec2(.32,.355);
    float z=.93-.825*p.z;
    float facing=dot(n,normalize(vec3(-.38,-.52,1.)));
    float bias=.0016+.0065*(1.-abs(facing));
    float blocker=z-texture2D(shadowMap,uv).r;
    float radius=.0012+.013*min(.22,max(0.,blocker));
    float shadow=0.;
    if (blocker<-.0003 || (blocker<.002 && facing<.15)) return 1.;
    for (int i=0;i<12;i++){
        float a=float(i)*2.39996;
        vec2 offset=vec2(cos(a),1.53*sin(a))*sqrt((float(i)+.5)/12.);
        float depth=texture2D(shadowMap,uv+offset*radius).r;
        shadow+=smoothstep(bias,bias+radius,z-depth);
    }
    return 1.-shadow*(.040-.010*min(1.,blocker*6.));
}
varying vec3 position;
varying vec3 normal;
varying vec4 color;
varying vec4 finish;
float field(vec2 p){
    return texture2D(grain,(p+.5)/256.).r-.5;
}
float walnut(vec2 p){
    float bend=field(p*vec2(1.8,4.))*.041+field(p*vec2(4.,9.))*.012;
    vec2 q=vec2(p.x,p.y+bend+.003*field(p*vec2(8.,35.)));
    q.y+=.007*sin(p.x*9.+p.y*14.)+.004*sin(p.x*15.+p.y*7.);
    float curl=field(q*vec2(6.,68.));
    float threads=field(q*vec2(14.,350.));
    float vessels=field(q*vec2(24.,720.));
    return 0.90+.26*field(q*vec2(2.,16.))+.22*curl+.135*threads+.105*vessels
        +.047*sin(1090.*q.y+11.*curl+4.*threads);
}
void main(){
    vec3 n=normalize(normal), v=normalize(eye-position);
    vec3 p=position;
    vec3 base=color.rgb;
    float ao=color.a;
    float vis=exposure(p,n);
    float kind=finish.z;
    if(kind>.5 && kind<3.5){
        vec2 q=kind<1.5?vec2(p.x,p.z+.85*p.y):kind<2.5?vec2(p.z,p.x+.83*p.y):vec2(p.y,p.x+.89*p.z);
        float g=walnut(q);
        base*=vec3(g,1.04*g,.96*g+.13);
        n=normalize(n+vec3(.019,.012,.023)*(g-1.));
    } else if(kind>3.5){
        base*=.74+.58*field(p.xz*920.);
    }
    vec3 key=normalize(vec3(-.65,-.86,1.2));
    vec3 fill=normalize(vec3(1.,-.6,.4));
    float k=max(dot(n,key),0.);
    float f=max(dot(n,fill),0.);
    float rim=max(dot(n,normalize(vec3(-.2,.86,.68))),0.);
    vec3 light=vec3(.343,.33,.32)+.545*k*vec3(1.,.94,.87)
               +.32*f*vec3(.81,.90,1.)+.32*rim;
    vec3 r=reflect(-v,n);
    float gloss=finish.y;
    float high=pow(max(0.,dot(r,key)),gloss*.37);
    float window=pow(max(0.,dot(r,normalize(vec3(.5,-1.,1.3)))),gloss*.15);
    float strip=pow(max(0.,dot(r,normalize(vec3(.25,.8,.41)))),gloss*.23);
    float edge=pow(1.-clamp(dot(v,n),0.,1.),4.);
    vec3 shine=vec3(.96,.86,.76)*high*.76+vec3(.88,.92,1.)*(window*.65+strip*.88)
        +(.06+.23*edge)*(.6+.4*r.z);
    vec3 rgb=(base*light*ao + shine*finish.x*(.4+.6*ao))*vis;
    if(kind>.5 && kind<3.5){
        rgb+=vec3(.68,.74,.88)*.16*pow(max(0.,r.z*.6+r.y*.8),10.)*ao*vis;
    }
    float glow=finish.w;
    if (abs(glow)>.001){
        vec3 accent=glow<0.?vec3(.30,.79,.98):vec3(1.,.64,.18);
        rgb=mix(rgb,accent,abs(glow)*.65)+.12*accent;
    }
    gl_FragColor=vec4(rgb,1.);
}
