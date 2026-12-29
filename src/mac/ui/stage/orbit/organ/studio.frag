#version 120
// World-space studio cards. A turned edge picks up the softbox as the
// viewer moves, while the pores remain fixed in the wood.
uniform sampler2D grain;
uniform sampler2D legends;
varying vec2 ink;
uniform vec3 eye;
uniform sampler2DShadow shadowMap;
uniform int view; // Case, open chambers, tonewheel, scanner
uniform float azimuth;

// Evaluate the receiver plane at each tap. In particular, the vertical
// faces of the keys are steep in the light's depth map.
float exposure(vec3 p,vec3 n){
    if(view>=2) return 1.;
    vec2 scale=vec2(.34,.525);
    vec2 uv=scale*(p.xy+vec2(.38,.52)*p.z)+vec2(.32,.355);
    float z=.93-.825*p.z;
    float facing=dot(n,vec3(-.38,-.52,1.));
    vec2 slope=.825*n.xy*sign(facing)/max(.24,abs(facing));
    z-=.00038+.00114*(abs(slope.x)+abs(slope.y));
    float distant=1.-shadow2D(shadowMap,vec3(uv,z-.045)).r;
    float radius=.0034+.007*distant;
    float light=shadow2D(shadowMap,vec3(uv,z)).r;
    for (int i=0;i<6;i++){
        float a=float(i)*2.39996;
        vec2 offset=vec2(cos(a),sin(a))*sqrt((float(i)+1.)/6.)*radius;
        light+=shadow2D(shadowMap,vec3(uv+scale*offset,z+dot(offset,slope))).r;
    }
    return 1.-(7.-light)*(.057-.012*distant);
}
varying vec3 position;
varying vec3 normal;
varying vec4 color;
varying vec4 finish;
float field(vec2 p){
    return texture2D(grain,(p+.5)/256.).r-.5;
}

// A log sliced along its length. Curl the core gently along both axes,
// so each cut reveals a different arc through the growth rings.
vec2 bend(vec2 p) {
    vec2 t=fract(p);
    vec2 uv=floor(p)+t*t*(3.-2.*t);
    return texture2D(grain,(uv+.5)/256.).rg-.5;
}
vec2 walnut(vec3 p,float footprint) {
    vec2 q=vec2(p.x,p.y+.8*p.z);
    vec2 warp=.042*bend(q*vec2(2.8,4.9))+.011*bend(q*vec2(6.,14.));
    warp+=.0028*bend(q*vec2(14.,31.));
    vec2 cut=(p.yz+warp)*3.7;
    float radius=length(fract(cut+.5)-.5);
    float rings=radius+.065*field(vec2(p.x*4.7,radius*11.));
    float cloud=field(q*vec2(3.1,12.));
    float early=field(vec2(3.*p.x,17.*rings));
    float late=field(vec2(6.*p.x,57.*rings));
    q.y+=warp.x+.75*warp.y;
    float fiber=field(q*vec2(14.,220.));
    float pores=field(q*vec2(56.,1034.))*(1.-smoothstep(.0005,.0035,footprint));
    float g=.927+.39*cloud+.32*early+.22*late+.21*fiber+.23*pores;
    return vec2(g,fiber+pores-.54*late);
}

// Broad, finite studio lights reflected by the lacquer. Use position as
// well as angle so that a highlight rolls across even a perfectly flat lid.
vec3 studio(vec3 p,vec3 r,float gloss) {
    vec3 d=normalize(r+vec3(.62,.43,.36)*(p-vec3(.22,.08,.46)));
    // A long top strip, a diffused north window, and two vertical flags.
    float top=d.z-.41+.21*d.x;
    float strip=exp2(-gloss*top*top-8.*(d.x+.66)*(d.x+.66))*max(0.,d.y);
    float edge=exp2(-gloss*(d.y+.25)*(d.y+.25)-1.5*d.z*d.z)*abs(d.x);
    float front=exp2(-4.3*d.x*d.x-gloss*.28*(d.y+.13)*(d.y+.13))*max(0.,d.z);
    float north=exp2(-gloss*.59*(d.z-.47)*(d.z-.47)-17.*(d.x-.24)*(d.x-.24))*max(0.,d.y);
    float window=exp2(-gloss*.82*(d.x+.43)*(d.x+.43)-4.*(d.z+.08)*(d.z+.08))*max(0.,-d.y);
    float rim=exp2(-gloss*(d.x-.64)*(d.x-.64)-11.*(d.z+.14)*(d.z+.14))*max(0.,d.y);
    float key=pow(max(0.,dot(d,normalize(vec3(-.74,-.65,.74)))),gloss*.23);
    return vec3(1.,.92,.81)*(6.*key+1.04*window+3.6*front)+vec3(.76,.85,1.)*(strip*4.3+north*1.95+4.9*edge+rim*.72)
           +.13+.115*d.z;
}

// A white key bounces light onto the adjacent black wall. Flat keytops
// catch the stage lights through the gap below the stop rail. The reflected
// height changes as each key rotates, even for stationary cameras.
vec3 keyLight(vec3 p,vec3 n,vec3 r,vec3 env,float kind) {
    float upper=step(-.096,p.y);
    float z=p.z-mix(.748,.809,upper);
    float back=mix(-.097,.033,upper)-p.y;
    float hit=z+back*r.z/max(.10,r.y);
    float lip=exp2(-21000.*(hit-.015)*(hit-.015))*upper;
    float felt=exp2(-26000.*(hit-.006)*(hit-.006));
    float mask=mix(.13,1.,smoothstep(.019,.092,hit));
    vec3 reflected=env*mask+lip*vec3(1.9,1.73,1.55)+felt*vec3(.83,.11,.05);
    vec3 light=mix(env,reflected,smoothstep(.78,.99,n.z)*smoothstep(.12,.26,r.y));
    float bounce=exp2(-11500.*(z-.008)*(z-.008));
    if(kind>7.5) light+=abs(n.x)*vec3(.89,.81,.71)*bounce;
    return light;
}

void main() {
    vec3 n=normalize(normal),v=normalize(eye-position);
    vec3 p=position;
    vec3 base=color.rgb;
    float ao=color.a;
    float vis=exposure(p,n);
    float kind=finish.z;
    float spec=finish.x;
    float footprint=length(fwidth(p));
    // Pre-filter narrow specular lobes across a curved edge. As the
    // camera pulls back a single pixel can span the full bevel.
    vec3 dx=dFdx(n),dy=dFdy(n);
    float angle=dot(dx,dx)+dot(dy,dy);
    float spread=1./(1.+.74*finish.y*min(angle,1.));
    if(kind>12.5){
        // Restrict the print to the top surface and keep the blank panel
        // beneath the drawbars clear. The shanks are satin nickel.
        float amount=texture2D(legends,ink,-.47).r;
        float face=dot(n,vec3(0.,-.581035,.813878));
        if(face>.97 && (kind>13.5 || abs(p.x)>.352)){
            vec3 tint=kind>14.5?vec3(1.,.97,.91):vec3(.96,.87,.70);
            base=sqrt(mix(base*base,tint*tint,amount));
            spec=mix(spec,.17,amount);
            ao=mix(ao,1.,amount);
        }
        kind=kind>14.5?9.:0.;
    }
    if(kind>9.5 || (kind>3.5 && kind<4.5)){
        vec2 q=vec2(p.x+p.y,p.z);
        if(kind>9.5){
            // Unwrap the cloth around its spindle. Keep the seam in the
            // opening so the weave never slides or jumps across the back.
            vec2 spoke=p.xy-vec2(1.04,.313);
            q.x=1.28805*fract(atan(spoke.x,-spoke.y)/6.2831853-azimuth);
        }
        float warp=cos(q.x*1860.)*cos(q.y*2745.);
        float weave=(1.-smoothstep(.0005,.003,footprint))*warp;
        base*=1.28+.49*field(q*406.)+.49*weave;
    }else if(kind>8.5){
        float brush=field(vec2(p.x*37.,(p.z+p.y)*1176.));
        base*=.94+.24*brush*(1.-smoothstep(.0006,.002,footprint));
    }else if(kind>.5 && kind<6.5){
        // Soft contact under the bass drum and the compression driver.
        // Both footprints are concentric with their spindles.
        if (p.x>.69 && n.z>.6 && (p.z<.10 || abs(p.z-.723)<.002)) {
            float radius=length(p.xy-vec2(1.04,.313));
            float disk=p.z<.10?.212:.08;
            ao*=.52+.48*smoothstep(.018,disk*1.18,radius);
        }
        vec3 cut=kind<1.5?p.xyz:kind<2.5?p.zxy:p.yxz;
        // Matched leaves on the 122 front, quarter-sawn oak on the pedals.
        if(kind>4.5 && kind<5.5) cut=vec3(p.z-.31,abs(p.x-1.04),.02);
        // The pedal rises about its X pivot. Cut the oak in the XY plane
        // so its flecks stay with the toe during travel.
        if(kind>5.5) cut=vec3(p.y,p.x,.06);
        vec2 grain=walnut(cut,footprint);
        if(kind>5.5) grain.x=mix(1.,grain.x,.70);
        base*=vec3(grain.x,grain.x*1.02-.02,grain.x*1.16-.105);
        vec3 slope=kind<1.5?vec3(.09,.85,1.):(kind<2.5||(kind>4.5 && kind<5.5))?vec3(1.,.83,.09):vec3(1.,.08,.89);
        n=normalize(n+slope*(.031*grain.y));
        spec*=1.+.24*grain.y;
        // Directional sheen under the clear coat.
        vec3 halfAngle=normalize(v+normalize(vec3(-.65,-.85,1.2)));
        float alignment=kind<1.5?halfAngle.x:kind<2.5?halfAngle.z:halfAngle.y;
        if(kind>4.5 && kind<5.5) alignment=halfAngle.z;
        float curl=alignment+.34*(grain.x-.97)+.065*grain.y;
        base+=vec3(.082,.047,.025)*exp2(-27.*curl*curl);
    }
    vec3 key=normalize(vec3(-.38,-.52,1.));
    vec3 fill=normalize(vec3(2.15,-.9,1.58)-p);
    vec3 edge=normalize(vec3(-1.18,1.4,1.86)-p);
    float falloff=dot(p-vec3(-.38,-.24,1.),p-vec3(-.38,-.24,1.));
    float k=max(dot(n,key),0.)*(.72+.49/(1.+2.7*falloff));
    float f=max(dot(n,fill),0.);
    float e=max(dot(n,edge),0.);
    vec3 light=vec3(.164,.159,.158)+.046*n.z
               +vec3(.90,.832,.765)*k*vis*vis
               +vec3(.205,.24,.313)*f+vec3(.22,.255,.34)*e;
    light+=vec3(.077,.052,.037)*max(0.,1.-p.z)*(.45-.55*n.z);
    vec3 r=reflect(-v,n);
    vec3 reflection=studio(p,r,finish.y*spread);
    float energy=sqrt(spread);
    reflection=mix(vec3(.12),reflection,.04+.96*energy);
    if(kind>8.5 && kind<9.5) reflection*=.37+.46*smoothstep(-.38,.65,r.x+p.x*.76);
    if(kind>6.5 && kind<8.5){
        reflection=keyLight(p,n,r,reflection,kind);
        // Warm bounce from the name rail in the curved waterfall noses.
        base+=vec3(.028,.016,.005)*max(-n.y,0.);
    }
    if(view==1){
        // A narrow inspection light just inside the front opening. The
        // shelf lips stay dark while the contours below them catch a rim.
        vec3 source=p.x<.6?vec3(-.18,.025,.57):vec3(1.11,.055,.61);
        vec3 delta=source-p;
        float reach=1./(1.+2.4*dot(delta,delta));
        float bounce=max(0.,dot(n,normalize(delta)));
        vec3 blue=normalize(vec3(-.68,.53,.38));
        float rim=pow(max(0.,dot(r,blue)),8.);
        light+=reach*(vec3(.61,.44,.29)*bounce+vec3(.16,.21,.29)*(.58+.42*n.z));
        reflection+=reach*(vec3(.44,.69,1.)*rim*3.8
                         +vec3(1.,.69,.37)*pow(max(0.,dot(r,normalize(delta))),7.)*2.4);
        vis=mix(vis,1.,.27);
    }
    if(view==2){
        // Brushed tool marks scatter the long studio lights along the
        // radius. The two fans stay put while the teeth pass through.
        float radius=length(p.xz);
        vec2 spoke=p.xz/max(.001,radius);
        vec2 axis=normalize(vec2(-.65,.78)+.3*v.xz);
        float lobe=pow(abs(dot(spoke,axis)),10.);
        float crossLight=pow(abs(dot(spoke,vec2(axis.y,-axis.x))),17.);
        float marks=field(vec2(1330.*radius,0.))*(1.-smoothstep(.0004,.0027,footprint));
        float face=smoothstep(.64,.96,-n.y);
        vec3 bands=vec3(.18,.17,.16)+vec3(.93,.94,1.)*lobe+.57*crossLight;
        reflection=mix(reflection,bands,face)*(.91+.35*marks);
        base*=.92+.14*marks;
        ao*=.66+.34*smoothstep(.043,.055,radius);
    }
    float fresnel=pow(1.-clamp(dot(n,v),0.,1.),5.);
    fresnel*=0.28+.72*energy;
    float metal=smoothstep(.44,.94,finish.x);
    float coat=spec*(.161+.83*fresnel)*(.85+.15*n.z);
    vec3 reflectance=mix(vec3(coat),base*base*.93,metal);
    vec3 lit=(1.-.165*metal)*base*base*light*ao*ao*vis
             +reflection*reflectance*ao*vis;
    // Soft roll-off leaves room for fine detail in ivory and polished trim.
    vec3 over=max(lit-.73,vec3(0.));
    vec3 rgb=sqrt(min(lit,vec3(.73))+.27*over/(over+.27));

    float glow=finish.w;
    if (abs(glow)>.001){
        vec3 accent=glow<0.?vec3(.30,.79,.98):vec3(1.,.64,.18);
        float w=abs(glow);
        if(view==1){
            // Illuminate the winding itself while preserving the metal cap.
            float edge=1.-max(0.,dot(n,v));
            rgb=mix(rgb,accent,w*.83)+w*(.37+.22*edge)*accent;
        }else{
            rgb=mix(rgb,accent,w*.65)+w*.12*accent;
        }
    }
    gl_FragColor=vec4(rgb,1.);
}
