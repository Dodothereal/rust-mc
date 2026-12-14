// Cairncurrent / near shore. Artist-authored display-referred palette.
struct Frame {
    clip: mat4x4f,
    inv: mat4x4f,
    light: mat4x4f,
    eye: vec4f,             // position, elapsed seconds
    sun: vec4f,             // direction towards sun, shore ordinal
    viewport: vec4f,        // internal w h, fog range, underwater amount
    weather: vec4f,         // squall, injury, tide change, quality
    keel: vec4f,            // hull position, heading and speed
    trail: array<vec4f,12>, // prior hull samples x, z, time, speed
    lamp: vec4f,            // centre and active flag
    carried: vec4f,         // hand lanterns, tone and strength
    rig: mat4x4f,
    region: vec4f,       // integer patch origin, span
    phase: vec4f,        // wrapped radians for two wind and two swell terms
    tide: vec4f,         // wrapped low and high ripple lattice offsets
    foam: vec4f,         // spray offset; emitter pulse; bounded wind time
    companion: vec4f,    // skipper feet, enabled
    chart: vec4i,        // local relief centre, local near-chunk centre
    optics: vec4f,       // visual range, sun-path enable, proof cutoff, water datum
    full: array<vec4u,32>,
};
@group(0) @binding(0) var<uniform> g: Frame;
@group(0) @binding(1) var cuts: texture_2d_array<f32>;
@group(0) @binding(2) var point: sampler;
@group(0) @binding(3) var slopes: texture_2d_array<f32>;
@group(1) @binding(0) var lightmap: texture_depth_2d;
@group(1) @binding(1) var cmp: sampler_comparison;
@group(2) @binding(0) var background: texture_2d<f32>;
@group(2) @binding(1) var surface_depth: texture_depth_2d;
@group(2) @binding(2) var linear_s: sampler;
@group(3) @binding(0) var paths: texture_2d<f32>;

fn sat(n:f32)->f32{return clamp(n,0.,1.);}
fn hash(p:vec2f)->f32{
    var t=fract(vec3f(p.xyx)*vec3f(.1031,.1030,.0973));
    t+=dot(t,t.yzx+33.33);
    return fract((t.x+t.y)*t.z);
}
fn noise(p:vec2f)->f32{
    let base=floor(p);let d=fract(p);let t=d*d*(3.-2.*d);
    return mix(mix(hash(base),hash(base+vec2f(1.,0.)),t.x),mix(hash(base+vec2f(0.,1.)),hash(base+vec2f(1.,1.)),t.x),t.y);
}
// The lattice wraps at integer cell edges. Wrap each corner rather
// than a UV, so the two neighbours on either side agree at the seam.
fn ocean_corner(i:vec2f)->f32{
    return hash(i-8192.*floor((i+4096.)/8192.));
}
fn ocean_noise(p:vec2f)->f32{
    if all(abs(p)<vec2f(4094.)){return noise(p);}
    let i=floor(p);let d=fract(p);let u=d*d*(3.-2.*d);
    return mix(mix(ocean_corner(i),ocean_corner(i+vec2f(1.,0.)),u.x),
      mix(ocean_corner(i+vec2f(0.,1.)),ocean_corner(i+vec2f(1.,1.)),u.x),u.y);
}
fn fbm(p:vec2f)->f32{
    return 0.53*noise(p)+0.268*noise(vec2f(-p.y,p.x)*2.09)+0.13*noise(p*4.55)+0.072*noise(p*9.39);
}
fn day()->f32{return smoothstep(-.14,.24,g.sun.y);}
fn dust()->f32{return (1.-smoothstep(.06,.56,abs(g.sun.y)))*smoothstep(-.19,.0,g.sun.y);}
fn gold()->vec3f{return mix(vec3f(1.,.966,.88),vec3f(1.,.655,.38),dust());}
fn gale()->bool{return g.sun.w>1.5;}
fn cavern()->bool{return g.sun.w>.5 && g.sun.w<1.5;}
fn zenith()->vec3f{
    let a=mix(vec3f(.18,.555,.79),vec3f(.295,.265,.58),dust());
    let base=mix(vec3f(.031,.055,.15),select(a,vec3f(.29,.215,.48),gale()),day());
    let wet=mix(vec3f(.06,.09,.13),vec3f(.285,.39,.45),day());
    return mix(base,wet,.81*g.weather.x);
}
fn horizon()->vec3f{
    if cavern(){return vec3f(.112,.127,.247);}
    let a=mix(vec3f(.81,.914,.915),vec3f(1.,.705,.48),dust());
    let sky=mix(vec3f(.12,.21,.33),select(a,vec3f(1.,.82,.78),gale()),day());
    return mix(sky,mix(vec3f(.102,.147,.201),vec3f(.45,.55,.63),day()),g.weather.x*.77);
}
fn aerial(d:vec3f)->vec3f{
    let hot=pow(max(0.,dot(d,g.sun.xyz)),9.);
    if cavern(){return horizon();}
    return mix(horizon(),zenith(),smoothstep(-.08,.82,d.y)) + gold()*hot*(.06+.16*dust())*day();
}
fn sky_colour(d:vec3f)->vec3f{
    var c=aerial(d);
    let dot_s=dot(g.sun.xyz,d);
    let dot_m=dot(-g.sun.xyz,d);
    let z=day();
    let t=g.eye.w;
    if cavern(){
        let sparkle=noise(floor(d.xy*64.+d.zz*34.));
        return c*vec3f(.88,.77,.94)+vec3f(.35,.91,.92)*smoothstep(.99,1.,sparkle)*.32;
    }
    if d.y>-.08{
        let uv=d.xz/(max(d.y,.0)+.16);
        let stars=uv*83.;
        let id=hash(floor(stars)+31.);
        let star=(1.-smoothstep(.06,.29,length(fract(stars)-.5)))*step(.976,id)*smoothstep(0.,.33,d.y);
        c+=vec3f(.89,.94,1.)*star*(1.-z*.98)*(.73+.25*sin(t*1.8+id*490.));
        if gale() || z<.5 {
            let beam=sin(d.z*4.1+d.x*3.1+t*.11)*.11+.42;
            let ribbon=exp(-abs(d.y-beam)*10.)*noise(vec2f(d.x*27.+t*.08,d.z*18.));
            c+=vec3f(.09,.55,.39)*ribbon*select(1.-z,.53,gale());
        }
        let corona=pow(max(dot_s,0.),24.)*.20+pow(max(dot_s,0.),241.)*.54;
        c+=gold()*corona*z;
        c+=vec3f(1.,.855,.61)*smoothstep(.99917,.99934,dot_s)*z;
        c+=vec3f(.79,.87,.99)*smoothstep(.9988,.9991,dot_m)*(1.-z);
        if d.y>.005 {
            let p=(uv*2.9+g.eye.xz*.0033)+g.region.xz*.0033+t*vec2f(.008,.002);
            let f=fbm(p+vec2f(20.,4.));
            let base=smoothstep(.496,.648,f+.17*g.weather.x);
            let rim=smoothstep(.48,.57,f) -smoothstep(.54,.65,f);
            let fill=(.93+.09*noise(p*4.))*mix(vec3f(.18,.24,.39),mix(vec3f(.88,.922,.98),vec3f(1.,.687,.562),dust()*.75),z);
            let cap=mix(fill,vec3f(1.,.998,.963)*(.25+.75*z),smoothstep(.49,.69,f));
            let cloud=cap*(1.-.33*g.weather.x)+gold()*(.095+corona*.42)*rim*z;
            c=mix(c,cloud,base*smoothstep(0.,.14,d.y)*.89);
            let high=fbm(vec2f(uv.x*1.6,uv.y*8.)+vec2f(-t*.012,221.));
            c+=vec3f(.13,.124,.105)*smoothstep(.6,.81,high)*z;
            // The high blue sky is still visible during the first drops.
            // A second, lower shelf closes over it as the soil starts to soak.
            // Preserve a soft warm break toward the sun rather than a flat tint.
            if g.weather.x>0.005 {
                let veil=fbm(uv*vec2f(2.2,3.8)+t*vec2f(.027,.011)+vec2f(52.,24.));
                let depth=smoothstep(.22,.79,f*.51+veil*.41+high*.18);
                let shade=mix(vec3f(.489,.589,.67),vec3f(.168,.247,.346),depth);
                let night=mix(vec3f(.124,.173,.244),vec3f(.037,.062,.107),depth);
                let dusk=gold()*(.13+.14*dust())*pow(max(dot_s,0.),5.)*(1.-depth*.74)*z;
                let weather=mix(night,shade,z)+dusk+vec3f(.029,.033,.039)*rim;
                c=mix(c,weather,smoothstep(.01,.27,d.y)*smoothstep(.10,.99,g.weather.x)*.95);
            }
        }
    }
    // The entire skyline is chart geometry. Only haze remains at infinity.
    c=mix(aerial(d),c,smoothstep(-.012,.07,d.y));
    return c;
}

struct Sheet {
    @builtin(position) pos:vec4f,
    @location(0) uv:vec2f
}
@vertex fn sheet(@builtin(vertex_index) n:u32)->Sheet{
    let uv=vec2f(f32((n<<1u)&2u),f32(n&2u));
    return Sheet(vec4f(uv*vec2f(2.,-2.)+vec2f(-1.,1.),.999999,1.),uv);
}
fn unproject(uv:vec2f,z:f32)->vec3f {
    let v=g.inv*vec4f(uv*vec2f(2.,-2.)+vec2f(-1.,1.),z,1.);
    return v.xyz/v.w;
}
// Finite twin sweeps of light in the gallery. Solve the closest distance
// between the eye ray and each moving axis. The first opaque hit limits
// the interval, so a wall or tree in front of the ray hides the shaft.
fn gallery_beam(eye_dir:vec3f,far_t:f32)->vec3f{
    if g.lamp.w<.5 {return vec3f(0.);}
    let f=g.eye.xyz-g.lamp.xyz;
    let a=g.eye.w*.832;
    let er=dot(f,eye_dir);
    var fog_light=0.;
    for(var j=0;j<2;j++){
        let side=select(1.,-1.,j==1);
        let d=normalize(vec3f(cos(a)*side,-.16,sin(a)*side));
        let b=dot(d,eye_dir);
        let u=clamp((dot(f,d)-er*b)/max(.0001,1.-b*b),2.,43.);
        let at=clamp(u*b-er,.01,far_t);
        let dist=length(f+at*eye_dir-u*d);
        let cone=.56+u*.068;
        let outer=1.-smoothstep(.17,1.3,dist/cone);
        let core=1.-smoothstep(.09,.47,dist/cone);
        let fade=smoothstep(1.,3.,at)*(1.-smoothstep(8.,45.,u))*(1.-smoothstep(51.,88.,at));
        fog_light+=(outer*.255+core*.13)*fade;
    }
    return vec3f(1.,.693,.295)*fog_light*(.9+.38*g.weather.x+.29*(1.-day()));
}
@fragment fn sky(s:Sheet)->@location(0)vec4f{
    let dir=normalize(unproject(s.uv,.9)-g.eye.xyz);
    return vec4f(sky_colour(dir)+gallery_beam(dir,240.),1.);
}
struct Input {
    @location(0) p:vec3f,
    @location(1) tex:vec4u,
    @location(2) n:vec4f,
    @location(3) color:vec4f,
};
struct Out {
    @builtin(position) pos:vec4f,
    @location(0) world:vec3f,
    @location(1) uv:vec2f,
    @location(2) @interpolate(flat) flags:vec2u,
    @location(3) n:vec4f,
    @location(4) color:vec4f,
};
// The nearest mesh may be in a neighbouring patch. Instance zero is
// the moving actor pass, already built directly in this camera frame.
fn wind(v:Input,idx:u32)->vec3f{
    var p=v.p;
    if idx!=0u{
        let n=idx-1u;
        let xz=(vec2f(f32(n%9u),f32(n/9u))-4.)*g.region.w;
        p+=vec3f(xz.x,-g.region.y,xz.y);
    }
    let t=g.foam.w;
    if (v.tex.w&48u)!=0u {
        let f=sin(p.x*.62+p.z*.21+t*1.7+g.phase.x)+sin(p.z*.88+t*2.52+g.phase.y)*.44;
        let s=select(.025,.092*(1.-f32(v.tex.y)/255.),(v.tex.w&32u)!=0u);
        p+=vec3f(f,.06*f,f*.47)*s*(1.+g.weather.x*1.8);
    }
    return p;
}
fn project(v:Input, p:vec3f, m:mat4x4f, land:bool)->Out{
    // Terrain-only edge marks live in the redundantly encoded UV endpoint,
    // never on moving sprites or the partial UVs under a creature's feet.
    let marker=min(v.tex.x,255u-v.tex.x);
    let stamp=land && marker>=16u && marker<32u;
    let mode=select(0u,(marker&15u)<<8u,stamp);
    let right=select(0.,1.,v.tex.x>127u);
    let uv=vec2f(select(f32(v.tex.x)/255.,right,stamp),f32(v.tex.y)/255.);
    return Out(m*vec4f(p,1.),p,uv,vec2u(v.tex.z,v.tex.w|mode),v.n,v.color);
}
@vertex fn vertex(v:Input,@builtin(instance_index) index:u32)->Out{return project(v,wind(v,index),g.clip,index!=0u);}
@vertex fn shadow_vs(v:Input,@builtin(instance_index) index:u32)->Out{return project(v,wind(v,index),g.light,index!=0u);}
@vertex fn hand(v:Input)->Out{return project(v,v.p,g.rig,false);}
@fragment fn shadow_cut(f:Out){
    if (f.flags.y&48u)!=0u && textureSampleLevel(cuts,point,f.uv,i32(f.flags.x),0.).a<.45 {discard;}
}
fn occlusion(p:vec3f,n:vec3f)->f32{
    let coord=g.light*vec4f(p+n*.031,1.);
    let uv=coord.xy*vec2f(.5,-.5)+.5;
    let edge=max(abs(coord.x),abs(coord.y));
    if edge>.999 || coord.z<=0. || coord.z>=1. || g.weather.w<.5 {return 1.;}
    let d=1./vec2f(textureDimensions(lightmap));
    let z=coord.z-.000235;
    var oc=textureSampleCompareLevel(lightmap,cmp,uv,z);
    if g.weather.w>1.5 {
        let o=d*.86;
        oc=oc+textureSampleCompareLevel(lightmap,cmp,uv+o,z)
            +textureSampleCompareLevel(lightmap,cmp,uv-o,z)
            +textureSampleCompareLevel(lightmap,cmp,uv+vec2f(o.x,-o.y),z)
            +textureSampleCompareLevel(lightmap,cmp,uv+vec2f(-o.x,o.y),z);
        oc*=.2;
    }
    return mix(oc,1.,smoothstep(.86,1.,edge));
}
fn fog(c:vec3f,p:vec3f)->vec3f{
    let gap=p-g.eye.xyz;
    let t=length(gap);
    let dir=gap/max(.001,t);
    // Air is thickest over low valleys. Attenuation depends on real optical
    // path length, not how many full-detail chunks just happen to be resident.
    // Three positions on the same ray: integrate low marine haze rather
    // than painting a stripe at the destination height. A ridge viewed
    // from above stays clear; a valley behind it still pools cool mist.
    let h0=g.eye.y+g.region.y;
    let h1=p.y+g.region.y;
    let bank=1.-smoothstep(vec3f(3.),vec3f(44.),vec3f(h0,mix(h0,h1,.5),h1));
    let low=dot(bank,vec3f(.166667,.666666,.166667));
    let lift=(1.-day())*.09+dust()*.13;
    let density=.00099+low*(.00048+.00123*lift)+g.weather.x*.0058;
    var veil=1.-exp(-t*density);
    if cavern() {veil=1.-exp(-t*.009);}
    let water=smoothstep(.03,1.,g.viewport.w);
    let submerged=1.-exp(-2.87*t/max(1.,g.viewport.z));
    veil=max(veil,submerged*water);
    let ahead=sat(dot(dir,g.sun.xyz));
    let rim=pow(ahead,10.)*day();
    let sky=aerial(dir);
    let milk=mix(horizon(),sky,.69);
    let cool=select(vec3f(.58,.78,.97),vec3f(.85,.65,.82),gale());
    let near=mix(milk*cool,milk,sat(.19+.57*rim+g.weather.x*.62+g.viewport.w));
    let air=select(mix(near,milk,smoothstep(120.,g.optics.x,t)),horizon(),cavern());
    let range_fade=smoothstep(g.optics.x-44.,g.optics.x,length(gap.xz));
    return mix(mix(c,air,veil),sky,range_fade)+gallery_beam(dir,t);
}

// Per-vertex occupancy mask keeps scenery out of built rooms, water and
// caves even while the exact horizon streams in a non-circular pattern.
fn detailed(p:vec2i)->bool {
    let c=vec2i(floor(vec2f(p)/16.))-g.chart.zw+32;
    if any(c<vec2i(0)) || any(c>=vec2i(64)) {return false;}
    let bit=u32(c.y*64+c.x);
    return (g.full[bit>>7u][(bit>>5u)&3u]&(1u<<(bit&31u)))!=0u;
}

// Breakers, reflected sky and the survey sea use one normal field. The
// three long swells have integer harmonics per 256 m chart tile. Chop is
// the slope of two advected wave trains, not screen-facing parallel ripples.
struct Breaker {
    n:vec3f,
    refraction:vec2f,
    open:f32,
    chop:f32,
};
fn breaker(p:vec3f,face:vec3f,ray:vec3f,wet:f32)->Breaker{
    let t=g.eye.w;
    let a=p.xz*.0245436926;
    let footprint=length(ray)/(max(160.,g.viewport.y)*max(.12,abs(ray.y)*inverseSqrt(max(.01,dot(ray,ray)))));
    let broad=vec3f(dot(a,vec2f(5.,17.)),dot(a,vec2f(-9.,11.)),dot(a,vec2f(19.,-5.)))+t*vec3f(1.09,-.87,1.31);
    let sweep=sin(broad);
    let open=ocean_noise(p.xz*.87+vec2f(-t*.29,t*.17)+g.tide.xy)-.5;
    let chop=ocean_noise(p.xz*2.9+vec2f(t*.42,-t*.54)+g.tide.zw)-.5;
    let ripple=vec2f(dot(p.xz,vec2f(.62,1.71))+t*1.35,dot(p.xz,vec2f(1.45,.49))+t*1.17)+g.phase.zw;
    let fine=sin(ripple+vec2f(open*2.95+sweep.y*1.3,sweep.z*.88+chop*1.22-open*1.64));
    let thread=vec2f(.34,.95)*fine.x+vec2f(.73,.25)*fine.y;
    let glass=vec2f(.20,.56)*sweep.x+vec2f(-.37,.41)*sweep.y+vec2f(.42,-.13)*sweep.z;
    let grain=vec2f(open,chop)*vec2f(.70,.65)*(1.-smoothstep(.10,.71,footprint));
    let rough=(glass*(1.-smoothstep(1.3,4.,footprint))+
        thread*.72*(1.-smoothstep(.24,1.8,footprint))+grain);
    let crest=(.042+.044*wet)*(1.+.117*(sweep.y-sweep.z));
    let n=normalize(face+vec3f(rough.x,.01,rough.y)*crest);
    return Breaker(n,rough*.63,open,chop);
}
fn pelagic(deepness:f32,tint:f32,shade:f32)->vec3f{
    let deep=select(vec3f(.021,.281,.377),vec3f(.08,.15,.348),cavern());
    let shallow=select(vec3f(.153,.656,.577),vec3f(.066,.61,.702),cavern());
    return mix(deep,shallow,sat(deepness*.93+tint))*(.66+.34*shade)*(.36+.64*day());
}
fn sheen(soil:vec3f,sky:vec3f,ray:vec3f,n:vec3f,r:vec3f,shade:f32,rain:f32)->vec3f{
    let fres=pow(1.-sat(abs(dot(ray,n))),3.1);
    let sun=sat(dot(r,g.sun.xyz));
    let glint=pow(sun,370.)*.91+pow(sun,32.)*.068;
    return mix(soil,sky,.082+.71*fres)+gold()*glint*shade*day()*(1.-.73*rain);
}
// A cap at the world's sea line is not the bottom of the lagoon or a wall
// to reflect. Distinguish it at the *sampled* address, not at the eye.
// The survey's submerged skirts are not a physical floor. Carry this bit
// only in the opaque pre-pass so the refracted and mirrored ray both know
// whether they hit real terrain, even at grazing incidence.
fn shallow_map(uv:vec2f)->bool{
    return textureLoad(background,vec2i(uv*g.viewport.xy),0).a<.8;
}

struct ReliefCell {
    @location(0) local: vec4i,
    @location(1) ink: vec4u,
    @location(2) skirt: vec4i,
};
struct Distant {
    @builtin(position) pos: vec4f,
    @location(0) world: vec3f,
    @location(1) colour: vec3f,
    @location(2) @interpolate(flat) flags: u32,
};
@vertex fn relief(a:ReliefCell, @builtin(vertex_index) n:u32)->Distant{
    let side=a.ink.w;
    let size=i32(side&31u);
    let chart_ink=side&224u;
    let plant=chart_ink==64u;
    let turf=chart_ink==96u;
    let sea=select(0u,32u,chart_ink==32u);
    let left=a.local.xy+g.chart.xy;
    let centre=left+size/2;
    let d=vec2f(centre)-g.eye.xz;
    let reach=g.optics.z+16.;
    if dot(d,d)>reach*reach || detailed(centre) {
        return Distant(vec4f(0.,0.,-1.,1.),vec3f(0.),vec3f(0.),0u);
    }
    let extent=f32(size);
    let lo=f32(a.local.z)-g.region.y;
    let hi=f32(a.local.w)-g.region.y-select(0.,.125,sea!=0u);
    let uv=vec2f(select(0.,1.,n%4u==1u||n%4u==2u),select(0.,1.,(n&2u)!=0u));
    let corner=vec2f(left);
    let sun=g.sun.xyz;
    let above=g.eye.y>hi;
    var at=corner+uv*extent;
    var normal=vec3f(0.,select(-1.,1.,above),0.);
    var y=select(lo,hi,above);
    let face=n/4u;
    var shade=1.;
    if face>0u {
        let axial=face==1u;
        let delta=select(d.y,d.x,axial);
        let plus=delta<0.;
        let id=select(2u,0u,axial)+select(0u,1u,plus);
        let bottom=select(f32(a.skirt[id])-g.region.y-select(0.,.125,f32(a.skirt[id])==g.optics.w),lo,plant);
        let axis=select(0.,extent,plus);
        let f=select(-1.,1.,plus);
        at=corner+select(vec2f(uv.x*extent,axis),vec2f(axis,uv.x*extent),axial);
        normal=select(vec3f(0.,0.,f),vec3f(f,0.,0.),axial);
        y=mix(min(hi,bottom),hi,uv.y);
        shade=select(.78+.18*uv.y,.80+.31*uv.y,plant);
    }
    let p=vec3f(at.x,y,at.y);
    let beam=sat(dot(sun,normal))*day()*(1.-.73*g.weather.x);
    let low=mix(vec3f(.14,.20,.35),vec3f(.47,.59,.78),day());
    let tint=vec3f(a.ink.rgb)/255.;
    var c=tint*(low*(.76+.24*normal.y)+gold()*(.65*beam)+.074)*shade;
    if cavern(){c=tint*vec3f(.36,.49,.70)*(.74+.26*normal.y);}
    var flags=side;
    if plant || turf {
        // Approximate open-sky irradiance at crown scale. Store the same
        // linear combination of ambient shade, direct light and return as
        // the detailed foliage shader. Hue comes from the actual atlas.
        let l=sat(dot(sun,normal));
        let daylight=day();
        let direct=select(l,.38+.62*l,plant)*daylight*(1.-.72*g.weather.x);
        let ambient=mix(vec3f(.17,.24,.39),vec3f(.445,.557,.714),daylight);
        let fill=vec3f(.103,.078,.050)*sat(1.-normal.y)*daylight*(.72+.28*normal.x-.17*normal.z);
        let moon=vec3f(.144,.102,.069)*(1.-daylight)*(1.-.52*g.weather.x)*.78;
        let light=ambient*(.8+normal.y*.2)+gold()*direct*.753+fill+vec3f(.078,.074,.083)+moon;
        let sky=select(light,vec3f(.32,.43,.68)*(.72+.3*normal.y)+vec3f(.17,.21,.3)*l,cavern());
        let cap=face==0u;
        let bark=u32(select(a.skirt.y,a.skirt.x,cap))&255u;
        let layer=select(bark,select(a.ink.y,a.ink.x,cap),turf);
        let dry=f32(a.ink.z)/90.;
        let grass=vec3f(213.+38.*dry,251.-12.*dry,251.-52.*dry)/255.;
        let soil=select(vec3f(.975),grass,cap);
        // A simplified crown exposes far fewer sky-facing terraces
        // than the real branches. Feed diffuse skylight back into the
        // single slab; the storm, night and cave terms still apply.
        let return_light=vec3f(.080,.125,.032)*daylight*(1.-.72*g.weather.x);
        let daylight_fill=select(vec3f(0.),return_light,plant && !cavern());
        c=select(tint,soil,turf)*(sky+daylight_fill)*shade;
        flags=side|(face<<8u)|(layer<<10u);
    }
    return Distant(g.clip*vec4f(p,1.),p,c,flags);
}
@fragment fn distant(i:Distant)->@location(0)vec4f{
    let gap=i.world-g.eye.xyz;
    let d=length(gap);
    let dir=gap/max(.1,d);
    // Average out subpixel needles on the distant relief, especially on
    // oblique slopes. Retain the block-scale colour under camera motion.
    let fp=max(length(dpdx(i.world)),length(dpdy(i.world)));
    let plant_class=i.flags&224u;
    let leaf=plant_class==64u;
    let turf=plant_class==96u;
    let face=(i.flags>>8u)&3u;
    let uv=select(i.world.xz,vec2f(select(i.world.x,i.world.z,face==1u),-i.world.y),face!=0u);
    let du=dpdx(uv);
    let dv=dpdy(uv);
    if dot(gap.xz,gap.xz)>g.optics.z*g.optics.z{discard;}
    let wave=i.world.xz+g.region.xz;
    var c=i.colour;
    if plant_class==32u {
        let wet=g.weather.x;
        let s=breaker(i.world,vec3f(0.,1.,0.),gap,wet);
        let r=reflect(dir,s.n);
        let soil=pelagic(0.,s.open*.066,1.);
        c=sheen(soil,sky_colour(r),dir,s.n,r,1.,wet);
    }else{
        if leaf || turf {
            // Use the *same* authored leaf plate and world-frequency mip as
            // the interactive cell. Take derivatives before wrapping the
            // coordinates: the last and first texels share one footprint.
            let layer=i32((i.flags>>10u)&255u);
            let cut=textureSampleGrad(cuts,point,fract(uv),layer,du,dv);
            // Meridian rebases in 256 m steps. Hash the low bits so camera
            // rebases and negative positions do not recolour a leaf.
            let cell=vec3f(vec3i(floor(i.world))&vec3i(255));
            let relief=mix(hash(cell.xz+cell.y*vec2f(.53,.71)),.5,smoothstep(.57,1.3,fp));
            // Needles 300 m away are still opaque clusters, not a second
            // hollow cube to look through. A gap represents the darker
            // spray behind it. Keep clusters stable under a camera turn.
            let mass=mix(.85+relief*.25,1.,smoothstep(185.,710.,d));
            c*=cut.rgb*mass*(.80+.20*cut.a);
            let peak=max(c.r,max(c.g,c.b));
            c/=1.+.44*max(0.,peak-.76);
        } else {
            let area=floor(vec3f(wave.x,i.world.y,wave.y)*1.012);
            let moss=mix(hash(area.xy+area.z*vec2f(.162,1.161)),.5,smoothstep(.57,1.3,fp));
            c*=mix(1.,.82+moss*.22,1.-smoothstep(121.,440.,d));
        }
    }
    return vec4f(fog(c,i.world),select(1.,.5,plant_class==32u));
}

// The tangent basis follows the actual face (including fingers or a
// tilted held cap). On distant cells the authored normal field converges
// continuously to its geometric orientation, not a sharpening kernel.
struct Grain {
    slope: vec3f,
    glint: f32,
    ridge: f32,
};
fn burnish(f:Out,du:vec2f,dv:vec2f,x:vec3f,y:vec3f,n:vec3f,hand:bool)->Grain{
    let base=Grain(n,0.,0.);
    let gap=g.eye.xyz-f.world;
    let dist2=dot(gap,gap);
    let far=select(dist2,0.,hand);
    let blend=(1.-smoothstep(196.,900.,far))*select(.81,1.,g.weather.w>1.5);
    if blend<.001 || f.flags.x==0u || (f.flags.y&48u)!=0u{return base;}
    let det=du.x*dv.y-du.y*dv.x;
    if abs(det)<.0000000001{return base;}
    let dx=x*dv.y-y*du.y;
    let dy=y*du.x-x*dv.x;
    let cut=textureSampleGrad(slopes,point,f.uv,i32(f.flags.x),du,dv);
    let carved=(cut.xyw-vec3f(.5019608))*blend;
    let grain=(dx*(carved.x*inverseSqrt(max(1e-18,dot(dx,dx))))+
               dy*(carved.y*inverseSqrt(max(1e-18,dot(dy,dy)))))*sign(det);
    return Grain(normalize(n+grain*.88),cut.b*blend,carved.z);
}
fn handlight(dst:vec3f,normal:vec3f,albedo:vec3f)->vec3f{
    if g.carried.w<.001 {return vec3f(0.);}
    // The light lives at the eye; every shaded point is already proved
    // visible along that ray by world depth. Do not light backs of walls.
    let to_eye=g.eye.xyz-dst;
    let r2=dot(to_eye,to_eye);
    if r2>=42.25 {return vec3f(0.);}
    let facing=sat(dot(to_eye,normal)*inverseSqrt(max(.0025,r2)));
    let range=(1.-smoothstep(10.,42.25,r2))/(1.+r2*.148);
    let glow=range*(.35+.65*facing);
    return g.carried.xyz*glow*(albedo*1.05+vec3f(.035))*(1.-.56*g.viewport.w);
}

@fragment fn solid(f:Out)->@location(0)vec4f{
    // Keep near magnification nearest-neighbour. A face receding at a
    // grazing angle gets two footprint taps only along its long axis;
    // a single isotropic mip erased the narrow side of copper seams.
    let du=dpdx(f.uv);
    let dv=dpdy(f.uv);
    let pixel=abs(du)+abs(dv);
    let x_axis=dpdx(f.world);
    let y_axis=dpdy(f.world);
    let sx=dot(du,du);
    let sy=dot(dv,dv);
    let use_u=sx>sy;
    var t:vec4f;
    if g.weather.w>1.5 && max(sx,sy)>max(.00115,min(sx,sy)*3.24) {
        let reach=select(dv,du,use_u)*.238;
        let a=du*select(1.,.53,use_u);
        let b=dv*select(.53,1.,use_u);
        t=.5*(textureSampleGrad(cuts,point,clamp(f.uv-reach,vec2f(0.),vec2f(1.)),i32(f.flags.x),a,b)
             +textureSampleGrad(cuts,point,clamp(f.uv+reach,vec2f(0.),vec2f(1.)),i32(f.flags.x),a,b));
    }else{
        t=textureSampleGrad(cuts,point,f.uv,i32(f.flags.x),du,dv);
    }
    if t.a<.42 {discard;}
    let c=t.rgb*f.color.rgb;
    let n=normalize(f.n.xyz);
    let sky=abs(f.n.w);
    let glow=f32(f.flags.y&15u)/15.;
    let held=(f.flags.y&128u)!=0u;
    let relief=burnish(f,du,dv,x_axis,y_axis,n,held);
    let faced=relief.slope;
    if held {
        // Rig positions are camera-local. Resolve the real sun into this
        // basis, not the held vertices into a fictitious patch at (0,0,0).
        let right=normalize(g.inv[0].xyz);
        let up=normalize(g.inv[1].xyz);
        let sun=g.sun.xyz;
        let key=vec3f(dot(sun,right),dot(sun,up),dot(sun,cross(right,up)));
        let v=normalize(-f.world);
        let rim=pow(sat(1.-dot(n,v)),2.8);
        let of_sky=sat(n.y*.5+.5);
        let turn=sat(dot(n,normalize(vec3f(-.51,.72,.44))));
        let lambert=sat(dot(faced,key));
        let halo=sat(.5+.5*dot(faced,key))*(.36+.64*rim);
        let shift=day()*(1.-.83*g.weather.x);
        let light=shift*(.39+.61*occlusion(g.eye.xyz,vec3f(0.,1.,0.)));
        let skywash=mix(vec3f(.46,.51,.69),vec3f(.65,.704,.768),day());
        let bounce=select(skywash,vec3f(.44,.55,.71),cavern());
        let sunbeam=select(gold()*light,vec3f(.18,.32,.4),cavern());
        let ambient=bounce*(.66+.23*of_sky)+vec3f(.042+turn*.205);
        var handlit=c*(ambient+sunbeam*(lambert*.31+halo*.08));
        handlit+=sunbeam*rim*halo*.052 + c*rim*.048;
        let reflection=pow(sat(dot(normalize(v+key),faced)),38.);
        handlit=handlit*(1.+relief.ridge*.57)+relief.glint*reflection*.43*sunbeam;
        let local=select(vec3f(1.,.565,.25),vec3f(.38,.866,1.),cavern());
        handlit+=local*f.color.w*c*.43;
        // Emission is carried by the same four low material bits as placed
        // blocks. Keep a little directional contrast for the lit facets.
        if glow>0. {
            let pulse=1.+.043*sin(2.1*g.eye.w+g.foam.z);
            let tint=c/max(.28,max(c.r,max(c.g,c.b)));
            let pane=smoothstep(.22,.85,dot(c,vec3f(.27,.57,.16)));
            let glass=(c*(.82+.13*turn)+tint*.072+vec3f(.013+rim*.033))*pulse;
            handlit=mix(handlit,glass,sqrt(glow)*(.12+.88*pane));
            let shoulder=max(.0,max(handlit.r,max(handlit.g,handlit.b))-.87);
            handlit/=(1.+shoulder*.62);
        }
        // Alpha is an internal coverage mask; held items are camera-local.
        return vec4f(handlit,0.);
    }
    let grass=(f.flags.y&48u)!=0u;
    let sunlit=day();
    let l=max(0.,dot(g.sun.xyz,faced));
    var shade=1.;
    if sunlit>0. && (l>0.||grass||((f.flags.y&64u)!=0u&&n.y>.9&&g.weather.x>.01)) {
        shade=occlusion(f.world,n);
    }
    let direct=select(l,.38+.62*l,grass)*shade*sunlit*(1.-g.weather.x*.72);
    let ambient=mix(vec3f(.17,.24,.39),vec3f(.445,.557,.714),sunlit);
    let hemi=(.8+n.y*.2)*(.25+sky*.75);
    let hot=select(vec3f(1.,.60,.29),vec3f(.22,.96,1.),cavern());
    // Sun-facing tops and soft return from the shore must both keep
    // colour detail. A small directional sky term separates the two walls
    // of a corner, even in the shade of a canopy.
    let bounce=sat(1.-n.y)*(.63+.37*sky)*sunlit;
    let fill=vec3f(.103,.078,.050)*bounce*(.72+.28*n.x-.17*n.z);
    let edge=f.flags.y>>8u;
    var plane=1.;
    if edge!=0u {
        let exposed=select(vec4f(0.),vec4f(1.),(vec4u(edge)&vec4u(1u,2u,4u,8u))!=vec4u(0u));
        let r=vec4f(f.uv.x,1.-f.uv.x,f.uv.y,1.-f.uv.y);
        let width=pixel.xxyy;
        let weight=(1.-smoothstep(vec4f(.011),vec4f(.035)+width*.52,r))
             *(1.-smoothstep(vec4f(.014),vec4f(.091),width));
        let lip=dot(exposed*weight,vec4f(.040,-.038,.082,-.071));
        plane+=lip*(.5+.5*sunlit);
    }
    var lit=c*(ambient*hemi+gold()*direct*.753+fill+vec3f(.078,.074,.083))*plane;
    // Under open sky, an opposing silver return keeps surface relief
    // readable after sunset. This is reflectance, not an emission flag:
    // it follows the face, is cut by its sky occlusion, and leaves interiors
    // and airless grottos dark. A warmer diffuse edge lets copper read as
    // copper instead of another blue chip in a slate face.
    let night=(1.-sunlit)*sky*(1.-.52*g.weather.x);
    let facing=sat(dot(faced,-g.sun.xyz));
    let silver=night*(.60+.23*facing+.17*sat(1.-n.y));
    lit+=c*(vec3f(.178,.128,.081)-.039*c)*silver;
    let V=normalize(g.eye.xyz-f.world);
    let reflectance=pow(max(dot(normalize(V+g.sun.xyz),faced),0.),14.);
    if grass {
        let back=pow(sat(dot(-V,g.sun.xyz)),4.);
        let pulp=vec3f(1.,.91,.54);
        lit+=pulp*gold()*c*back*(.13+.36*shade)*sky*sunlit;
    }
    if cavern(){
        lit=c*(vec3f(.32,.43,.68)*(.72+.3*n.y)+vec3f(.17,.21,.3)*sat(dot(n,g.sun.xyz)));
    }
    let edge_light=dot(faced-n,vec3f(.17,.53,-.25));
    lit*=max(.68,1.+relief.ridge*.49+edge_light);
    lit+=gold()*reflectance*reflectance*relief.glint*sunlit*shade*(.21+.38*g.weather.x);
    lit+=c*hot*f.color.w*.85;
    lit+=handlight(f.world,faced,c)*(1.-.40*sky*sunlit);
    if glow>0. {
        // Keep the setting around inlaid gems cool: light belongs to
        // bright facets, not the entire square of their parent stone.
        let enamel=smoothstep(.15,.80,max(c.r,max(c.g,c.b)));
        lit=mix(lit,c*(1.06+.073*sin(g.eye.w*2.1+f.world.x+g.foam.z)),sqrt(glow)*(.37+.56*enamel));
        lit+=c*reflectance*.17;
    }
    if (f.flags.y&64u)!=0u && g.weather.x>.01 && n.y>.9 && !grass {
        let p=f.world.xz;
        let wetland=ocean_noise(p*1.14+g.tide.xy);
        let sheet=smoothstep(.12,.77,wetland+g.weather.x*.3);
        let wet=g.weather.x*(.52+.48*sheet);
        let rim=pow(1.-sat(dot(V,n)),3.3);
        let sky_reflection=aerial(reflect(-V,n));
        lit=mix(lit,lit*vec3f(.69,.75,.79),wet);
        lit=mix(lit,sky_reflection,(.046+.28*rim)*sheet*wet);
        lit+=gold()*reflectance*.17*wet*sunlit*shade;
    }
    // A single, narrow sun-side catch and a dark turn on free parcels.
    // Use real UVs so it follows the spinning model instead of pulsing.
    // The effect vanishes before a face falls below eight pixels.
    if f.n.w < 0. {
        let w=clamp(pixel,vec2f(.002),vec2f(.25));
        let r=min(f.uv,1.-f.uv)/w;
        let border=(1.-smoothstep(.3,1.42,min(r.x,r.y)))*(1.-smoothstep(.055,.122,max(w.x,w.y)));
        let flank=1.-abs(dot(n,V));
        let spark=.53+.47*n.x+.20*n.y;
        let return_light=mix(vec3f(.22,.31,.40),vec3f(.82,.76,.58),sky*sunlit);
        lit*=1.+.18*(.52+flank);
        lit=mix(lit,return_light*max(.1,spark)*(.5+.56*flank),border*.69);
        lit+=return_light*(.042+.076*flank*flank);
    }
    // A soft contact stain plus a small sunward-displaced penumbra
    // anchors quick steps, even between directional shadow-map updates.
    if g.companion.w>0. && n.y>.69 {
        let step=g.companion.y-f.world.y;
        let p=f.world.xz-g.companion.xz;
        if step >= -.012 && step < 1.18 && dot(p,p)<1.9 {
            let drift=p+g.sun.xz*(.24+.27*step);
            let weight=max(0.,1.-step*.85);
            let contact=.34*exp(-dot(p,p)*14.);
            let penumbra=.21*direct*exp(-dot(drift,drift)*8.);
            lit*=1.-weight*(contact+penumbra);
        }
    }
    // Hue-preserving shoulder instead of clipping bright sand to paper.
    let hot_peak=max(lit.r,max(lit.g,lit.b));
    let extra=max(0.,hot_peak-.785);
    lit*=min(1.,(.785+extra/(1.+3.45*extra))/max(.001,hot_peak));
    return vec4f(fog(lit,f.world),1.);
}

fn reads(uv:vec2f)->vec3f{
    return textureSampleLevel(background,linear_s,uv,0.).rgb;
}
fn depth(uv:vec2f)->f32{
    return textureLoad(surface_depth,vec2i(clamp(uv*g.viewport.xy,vec2f(0.),g.viewport.xy-vec2f(1.))),0);
}

// The streak pass is real geometry clipped by scene depth. No screen-space
// weather is drawn over a closed room, gloves, map or paused menu.
@fragment fn shower(f:Out)->@location(0) vec4f {
    let edge=abs(f.uv.x*2.-1.);
    let height=f.uv.y;
    var a=(1.-smoothstep(.07,.96,edge))*(1.-smoothstep(.03,1.,height))*(.47+.12*height);
    var c=vec3f(.72,.86,1.);
    if f.flags.x==1u {
        let arc=abs(edge-(.22+.73*height));
        a=(1.-smoothstep(.04,.31,arc))*(1.-smoothstep(.50,1.,height))*.78;
        c=vec3f(.87,.97,1.);
    } else if f.flags.x==2u {
        let rim=abs(length(f.uv*2.-1.)-.82);
        a=(1.-smoothstep(.02,.16+.18*f.n.w,rim))*.64;
    }
    let distance=length(g.eye.xyz-f.world);
    let lamp=g.lamp.w*sat(1.-length(f.world-g.lamp.xyz)*.155);
    c=mix(c,vec3f(1.,.80,.42),lamp);
    c*=.53+.47*day()+.15*lamp;
    return vec4f(c,a*f.color.w*g.weather.x*sat(1.34-distance*.024));
}

// Each leaded pane participates in a colour-only transmission pass. Empty
// cells are not a stand-in for glass: the pane still has collision, catches
// weather, joins neighbours, and can be retrieved intact from either side.
@fragment fn glazing(f:Out)->@location(0) vec4f {
    let uv=f.pos.xy/g.viewport.xy;
    if f.pos.z>=depth(uv) {discard;}
    let n=normalize(f.n.xyz);
    let to_eye=g.eye.xyz-f.world;
    let d=length(to_eye);
    let v=to_eye/max(.001,d);
    let t=g.eye.w;
    let lead=textureSampleLevel(cuts,point,f.uv,i32(f.flags.x),0.);
    let edge=min(f.uv,1.-f.uv);
    let rim=min(edge.x,edge.y);
    let fres=pow(1.-sat(dot(v,n)),3.);
    let reflected=aerial(reflect(-v,n));
    let shine=sat(dot(reflect(-v,n),g.sun.xyz));
    let daylight=day();
    let lead_light=.36+daylight*.59+.35*f.color.w;
    let detail=1.-smoothstep(8.,26.,d);
    let phase=fract(f.uv.x+f.uv.y*.63+dot(v,vec3f(.21,.17,.13)));
    let gleam=(1.-smoothstep(.02,.08,abs(phase-.49)))*(.19+.45*fres);
    let bevel=(1.-smoothstep(.080,.106,rim))*smoothstep(.069,.084,rim);
    let metal=1.-smoothstep(.056,.067,rim);
    var alpha=.11+fres*.46+gleam*detail;
    var c=mix(vec3f(.24,.74,.77),reflected,.51)+gold()*(.22*gleam+pow(shine,148.)*.96)*daylight;
    c+=vec3f(.68,.87,.94)*bevel*.65;
    alpha+=bevel*.33;
    let skyward=(f.flags.y&64u)!=0u;
    if skyward && g.weather.x>.01 && detail>0. {
        // Droplets bead on the flat skylight, creep down the side panes.
        // Seen from underneath the drops remain on the far face of the roof.
        let side=abs(n.y)<.8;
        let pos=vec2f(f.uv.x*7.,f.uv.y*6.);
        let seed=hash(vec2f(floor(pos.x),.29));
        let shift=select(0.,t*(.09+.18*seed),side);
        let grid=pos+vec2f(0.,shift);
        let i=floor(grid);
        let id=hash(i+vec2f(.5,seed));
        let cycle=fract(t*(.37+.45*id)+id*15.);
        let center=mix(vec2f(.20),vec2f(.80),vec2f(hash(i),hash(i+3.1)));
        let local=(fract(grid)-center)*vec2f(1.,select(.92,.56,side));
        let radius=.045+.098*id;
        let bead=1.-smoothstep(radius*.64,radius,length(local));
        let face=detail*g.weather.x*smoothstep(.04,.26,cycle)*(1.-smoothstep(.77,1.,cycle));
        let water=face*bead;
        c+=water*(.72-1.6*local.y)*vec3f(.5,.71,.83);
        alpha+=water*.67;
    }
    // A solid copper rim and triangular fillets make the plane legible
    // even against a bright sky or with the weather disabled.
    let fillet=1.-smoothstep(.163,.19,edge.x+edge.y);
    let frame=max(metal,fillet);
    let reflected_light=sat(.18+.82*daylight);
    let frame_c=lead.rgb*(lead_light+.19*reflected_light)+gold()*.048;
    return vec4f(fog(mix(c,frame_c,frame),f.world),sat(mix(alpha,1.,frame)));
}

// Use an unfiltered integer address in the working attachment, not the
// presentation size. Preserve the complete colour and the coverage channel.
@fragment fn transfer(s:Sheet)->@location(0)vec4f{
    let sample=textureLoad(background,vec2i(s.pos.xy),0);
    return vec4f(sample.rgb,1.);
}

@fragment fn sea(f:Out)->@location(0)vec4f{
    let uv=f.pos.xy/g.viewport.xy;
    if f.pos.z>=depth(uv){discard;}
    let p=f.world;
    // A missing chart neighbour is *unknown*, not an air pocket. Never
    // display an artificial wall between two open-water columns. Actual
    // steps, runoff, falls and placed ceilings are independent of this guard.
    if f.n.y<.5 && p.y+g.region.y<g.optics.w && f.color.z<.001 &&
       all(abs(f.color.xy*255.-vec2f(128.))<vec2f(.51)) &&
       !detailed(vec2i(floor(p.xz+f.n.xz*.25))) {discard;}
    let t=g.eye.w;
    let raining=select(0.,g.weather.x,(f.flags.y&64u)!=0u);
    let gap=p-g.eye.xyz;
    let surface=breaker(p,f.n.xyz,gap,raining);
    let wave=surface.open;
    let chop=surface.chop;
    let ripple=surface.refraction;
    let n=surface.n;
    let into=normalize(gap);
    let refl=reflect(into,n);
    let near_surface=1.-smoothstep(8.,30.,length(gap));
    // Suppress screen-space shearing on long reflected shorelines. Keep
    // the refracted waterline in the framebuffer at a steep approach.
    let uvp=clamp(uv+ripple*(.00052+.00185*near_surface),vec2f(.0005),vec2f(.9995));
    let q=select(uv,uvp,depth(uvp)>f.pos.z);
    let behind=unproject(q,depth(q));
    let thick=select(min(length(behind-p),16.),16.,shallow_map(q));
    let clear=exp(-thick*.48);
    var mirror=sky_colour(refl);
    // March against the opaque depth buffer; never reflect other water.
    if g.weather.w>1.5 && refl.y>.0 {
        var probe=p;
        var step_size=.17;
        for(var i=0;i<19;i++){
            probe+=refl*step_size;
            step_size*=1.25;
            let ca=g.clip*vec4f(probe,1.);
            let hit=ca.xy/ca.w*vec2f(.5,-.5)+.5;
            if ca.w<.04 || any(hit<vec2f(.001)) || any(hit>vec2f(.999)){break;}
            let sampled=depth(hit);
            if sampled<ca.z/ca.w{
                var a=probe-refl*(step_size/1.25);
                var b=probe;
                var refined=hit;
                for(var j=0;j<4;j++){
                    let m=(a+b)*.5;
                    let proj=g.clip*vec4f(m,1.);
                    let mid=proj.xy/proj.w*vec2f(.5,-.5)+.5;
                    if depth(mid)<proj.z/proj.w{b=m;refined=mid;}else{a=m;}
                }
                let bank=unproject(refined,depth(refined));
                if shallow_map(refined){break;}
                let dist=length(b-bank);
                let fade=sat((.5-max(abs(refined.x-.5),abs(refined.y-.5)))*12.);
                mirror=mix(mirror,reads(refined),fade*(1.-smoothstep(.22+step_size*.6,step_size*4.,dist))*.94);break;
            }
        }
    }
    let shadow=occlusion(p,n);
    let d=day();
    var base=pelagic(clear,f.color.w*.55+wave*.066,shadow);
    // Red disappears first. A small crossing of two phase-locked waves
    // lays a soft moving caustic only on the visible, sunlit shallows.
    let floor_colour=reads(q)*mix(vec3f(.42,.82,.86),vec3f(.96,1.,.97),clear);
    let sunlit=select(d*shadow*(1.-raining)*near_surface,0.,cavern());
    let crossing=1.-smoothstep(.0,.045,abs(wave+.59*chop-.067));
    let projected=floor_colour*(1.+.118*crossing*sunlit);
    base=mix(base,projected,.76*clear);
    var result=sheen(base,mirror,into,n,refl,shadow,raining);
    let foam=(1.-smoothstep(.27,.55,thick+.08*wave))*(.4+.28*chop);
    result=mix(result,vec3f(.78,.97,.93),foam*(.41+.36*shadow)*(.32+.68*d));
    // Only the simulated surface carries a current. Two overlapping drifts
    // advect the flecks using a local slope; as one phase resets, its weight
    // reaches zero. No growing displacement or discontinuity at a bend.
    let drift=(f.color.xy*255.-vec2f(128.))/127.;
    let force=sat(length(drift));
    let fall=f.color.z;
    let reach=1.-smoothstep(17.,34.,distance(p,g.eye.xyz));
    if max(force,fall)*reach>.015 {
        let cycle=fract(t*.73);
        let other=fract(cycle+.5);
        let reset=abs(2.*cycle-1.);
        let q1=p.xz*2.9+g.tide.zw;
        let q2=p.xz*12.+g.foam.xy;
        let pull=drift*(1.12-.13*wave+.08*chop);
        // Multiply the wrapped base only by integers; the seam remains
        // exact even where the camera changes its floating origin.
        let pulse=mix(ocean_noise(q1-cycle*pull*2.9),ocean_noise(q1-other*pull*2.9),reset);
        let fine=mix(ocean_noise(q2-cycle*pull*12.),ocean_noise(q2-other*pull*12.),reset);
        let seam=smoothstep(.57,.74,pulse+.20*(fine-.5));
        let spume=smoothstep(.38,.75,fine+.17*seam);
        var thread=force*(.64*seam+.32*spume)*(.4+.60*spume);
        let slip=sat((.67-pulse)*force);
        var veil=slip;
        if fall>.005 {
            // Trails stretch vertically down the cliff and burst white at
            // the foot. A sheet's front and back agree in world space.
            let lane=select(q2.x,q2.y,abs(f.n.x)>.5);
            let altitude=p.y+g.region.y;
            let trickle=ocean_noise(vec2f(lane+.41*chop,altitude*1.41+t*3.47));
            let strands=smoothstep(.30,.81,trickle);
            let bubbles=smoothstep(.46,.79,ocean_noise(vec2f(lane*2.+.78*wave,altitude*4.4+t*10.4)));
            let bubbling=smoothstep(.27,.75,fine+.26*wave);
            let foamfall=select(.13+strands*(.49+.43*bubbles),bubbling*.83,f.n.y>.5);
            thread=max(thread,fall*foamfall);
            veil=max(veil,fall*(1.-strands)*.69);
        }
        let surf=mix(vec3f(.17,.55,.57),vec3f(.85,.99,.97),(.53+.47*shadow)*(.38+.62*d));
        result=mix(result,result*vec3f(.41,.78,.85),veil*reach);
        result=mix(result,surf,sat(reach*thread));
    }
    // The bow wave follows the live keel. The diverging braids are laid
    // down on the sea and continue to spread when the helm turns or stops.
    var wash=0.;
    var hollow=0.;
    if g.keel.w>.1 {
        let fwd=vec2f(sin(g.keel.z),-cos(g.keel.z));
        let along=dot(g.keel.xy-p.xz,fwd);
        let port=abs(dot(p.xz-g.keel.xy,vec2f(-fwd.y,fwd.x)));
        let aft=max(.0,along+.93);
        let energy=sat(g.keel.w*.13);
        let crest=abs(port-(.16+sqrt(aft)*.49+aft*.14)+wave*.087);
        let sweep=smoothstep(-1.16,-.6,along)*(1.-smoothstep(.38,2.1,along));
        wash=energy*sweep*(1.-smoothstep(.026,.19,crest))*.68;
    }
    if g.trail[0].w>.1 && distance(g.trail[0].xy,p.xz)<28. {
        var lead=select(g.trail[0].xy,g.keel.xy,g.keel.w>.0);
        var age0=.0;
        var best=100.;
        var distance_to=99.;
        var age=0.;
        var speed=0.;
        for(var i=0;i<12;i++){
            let sample=g.trail[i];
            if sample.w<=.01 {break;}
            let delta=sample.xy-lead;
            let f=sat(dot(p.xz-lead,delta)/max(.0001,dot(delta,delta)));
            let local=p.xz-lead-delta*f;
            let r2=dot(local,local);
            let age1=g.eye.w-sample.z;
            if r2<best{
                best=r2; distance_to=sqrt(r2); age=mix(age0,age1,f); speed=sample.w;
            }
            age0=age1;lead=sample.xy;
        }
        let edge=distance_to-(.61+age*(1.15+speed*.04)+.09*wave+.07*chop);
        let rim=1.-smoothstep(.02,.16+age*.16,abs(edge));
        let fringe=1.-smoothstep(.0,.06+age*.05,abs(edge+.23+chop*.13));
        let ripple2=.5+.5*cos(age*62.+distance_to*distance_to*1.38+wave*5.);
        let fade=smoothstep(.02,.16,age)*(1.-smoothstep(.34,1.40,age))*sat(speed*.114);
        hollow=fade*sat(1.-distance_to+age*.64);
        wash+=fade*(rim*.67+fringe*.235)+hollow*ripple2*.18;
    }
    if wash>.001 {
        let cells=ocean_noise(p.xz*12.+vec2f(t*1.64,-t*1.40)+g.foam.xy);
        let grit=smoothstep(.11,.76,cells+chop*.79);
        let dust2=.26+.74*grit;
        result=mix(result,vec3f(.72,.955,.934),sat(wash*dust2));
    }
    if raining>.02 && f.n.y>.9 && distance(p,g.eye.xyz)<24. {
        let space=p.xz*1.5;
        let cell=floor(space);
        let local=fract(space)-.5;
        let stable_cell=cell-floor(cell/384.)*384.;
        let id=hash(stable_cell);
        let life=fract(t*(1.8+.51*id)+id*113.);
        let center=vec2f(hash(stable_cell+10.1),hash(stable_cell+13.8))*.4-.2;
        let ring=abs(length(local-center)-(.018+.24*life));
        let edge=1.-smoothstep(.003,.024,ring);
        let fade=1.-smoothstep(10.,24.,distance(p,g.eye.xyz));
        result+=vec3f(.18,.26,.34)*fade*edge*raining*(1.-life);
    }
    return vec4f(fog(result,p),1.);
}
// Integrate a real finite ray segment, not a radial blur of the sky.
// The centre sample is blocked by actual alpha-tested foliage and masonry
// even when the sun is off screen. A rotating larger cone estimates how
// confined each aperture is, so open sky doesn't wash out like a projector.
@fragment fn scatter(s:Sheet)->@location(0)vec4f{
    let eye=g.eye.xyz;
    let direction=normalize(unproject(s.uv,.9)-eye);
    let towards=dot(direction,g.sun.xyz);
    if towards<-.38 {return vec4f(0.);}
    let opaque=length(unproject(s.uv,depth(s.uv))-eye);
    let stop=min(34.,opaque);
    let samples=select(15,select(32,48,g.weather.w>2.5),g.weather.w>1.5);
    let dx=stop/f32(samples);
    // Quadratically spaced taps keep sampling near enough to the viewer
    // to see a single aperture leading into bright sky 30+ metres behind.
    let origin=(g.light*vec4f(eye,1.)).xyz;
    let step_l=(g.light*vec4f(direction*dx,0.)).xyz;
    let pattern=floor(s.pos.xy);
    // Reduce grain at high quality. Keep a little deterministic dither
    // in the short path to hide discrete sampling intervals.
    let at=.5+select(.137,.068,g.weather.w>1.5)*(hash(pattern)-.5);
    var t=0.;
    var w=1.;
    var flux=0.;
    var thin=0.;
    var dir=vec2f(.0068,.0125);
    for(var i=0;i<samples;i++){
      let step=.34+1.32*(f32(i)+.5)/f32(samples);
      let coord=origin+step_l*(t+step*at);
      let uv=coord.xy*vec2f(.5,-.5)+.5;
      let z=coord.z-.00002;
      let vis=textureSampleCompareLevel(lightmap,cmp,uv,z);
      let outer=textureSampleCompareLevel(lightmap,cmp,uv+dir,z);
      let inner=textureSampleCompareLevel(lightmap,cmp,uv-dir*.61,z);
      let atten=exp(-.142*dx*step);
      let e=w*(1.-atten)*vis;
      flux+=e;
      thin+=e*(1.-.5*(outer+inner));
      dir=vec2f(-.73737*dir.x-.67549*dir.y,.67549*dir.x-.73737*dir.y);
      t+=step;
      w*=atten;
    }
    let arc=smoothstep(-.38,-.16,towards);
    return vec4f(flux*arc,thin*arc,stop/34.,sat(towards));
}

// Edge-aware reconstruction of the one-third linear resolution volume.
// When a beam ends at a trunk, a neighbouring piece of sky cannot bleed
// through the edge. A stochastic shadow sample never moves with the clock.
fn shafts(uv:vec2f)->vec3f{
    let dims=vec2i(textureDimensions(paths));
    let h=vec2f(dims)*uv-.5;
    let lo=vec2i(floor(h));
    let f=fract(h);
    let stop=min(1.,length(unproject(uv,depth(uv))-g.eye.xyz)/34.);
    var packed=vec3f(0.);
    var weight=.0;
    for(var n=0;n<4;n++){
        let o=vec2i(n&1,n>>1);
        let q=textureLoad(paths,clamp(lo+o,vec2i(0),dims-1),0);
        let a=mix(1.-f,f,vec2f(o));
        // A shorter path still lies in front of this pixel, including
        // narrow holes through the cutout. The reverse is unsafe: reject
        // long samples that could project through a closer opaque face.
        let error=q.z-stop;
        let err=clamp(error,-.65,0.)*4.8+max(error,0.)*42.;
        let k=(a.x*a.y+.036)/(1.+err*err);
        packed+=q.xyw*k;
        weight+=k;
    }
    let light=packed/max(.039,weight);
    let alignment=light.z;
    let phase=.12+.48*alignment*alignment+.76*pow(alignment,6.);
    let core=.67+.58*smoothstep(.03,.25,light.y);
    // Strongest in leaf apertures. Unbroken sun over the sea must not
    // have a comparable milk veil, even with reflection at grazing angles.
    let low_sun=dust();
    let irradiance=(light.x*.021+light.y*(2.03+.29*low_sun)*core)*phase;
    // Gentle highlight shoulder: preserve structure in the hottest beams.
    let energy=irradiance/(1.+.49*irradiance*irradiance);
    let warm=mix(vec3f(1.,.892,.668),gold(),.62*dust());
    let gate=smoothstep(.015,.145,g.sun.y)*(1.-g.weather.x)*(1.-g.viewport.w);
    return warm*energy*gate;
}

fn lumin(c:vec3f)->f32{return dot(c,vec3f(.299,.587,.114));}
@fragment fn grade(s:Sheet)->@location(0)vec4f{
    let px=1./g.viewport.xy;
    var uv=s.uv;
    let t=g.eye.w;
    let under=g.viewport.w;
    uv+=vec2f(sin(uv.y*23.+t*2.3),cos(uv.x*33.+t*2.9))*.0018*under;
    var c=reads(uv);
    if g.weather.w>.5 {
        let n=reads(uv-vec2f(0.,px.y));let e=reads(uv+vec2f(px.x,0.));
        let w=reads(uv-vec2f(px.x,0.));let a=reads(uv+vec2f(0.,px.y));
        let edge=vec2f(lumin(w)-lumin(e),lumin(n)-lumin(a));
        let contrast=length(edge);
        let dir=vec2f(-edge.y,edge.x)/max(.001,contrast)*px;
        let close=(reads(uv+dir*.59)+reads(uv-dir*.59))*.5;
        c=mix(c,close,smoothstep(.075,.28,contrast)*.61);
        c+=max(vec3f(0.),(n+e+w+a)*.25-.80)*.14;
        if g.optics.y>.5 {
            let air=shafts(uv)*textureSampleLevel(background,linear_s,uv,0.).a;
            c+=air*(1.-.91*clamp(c,vec3f(0.),vec3f(1.)));
        }
    }
    // A very light sea-coloured toe and honey shoulder, restricted to
    // uninjured daylight. Preserve night navigation, fog and diving cues.
    let daylight=select(day()*(1.-g.weather.x)*(1.-under),0.,cavern());
    let strength=daylight*(1.-g.weather.y);
    let bright=lumin(c);
    let contrast=bright*(1.-bright)*(bright-.48);
    c+=vec3f(.235,.243,.218)*contrast*strength;
    let tint=vec3f(-.014,.004,.021)*(1.-smoothstep(.08,.47,bright))
       +vec3f(.026,.008,-.012)*smoothstep(.42,.89,bright);
    c+=tint*strength*sat((1.-bright)*5.)*sat(bright*6.);
    let fp=uv-.5;
    let edge=smoothstep(.045,.59,dot(fp,fp));
    c=(c-.45)*1.04+.45;
    c=mix(vec3f(lumin(c)),c,1.055);
    c=mix(c,c*vec3f(.32,.68,.81)+vec3f(.025,.16,.21),under);
    c*=1.-edge*.22;
    c=mix(c,vec3f(.84,.19,.09),g.weather.y*(.15+.71*edge));
    c=mix(c,vec3f(1.,.945,.84),g.weather.z);
    c+=(hash(floor(s.pos.xy))-.5)*.004;
    return vec4f(c,1.);
}
