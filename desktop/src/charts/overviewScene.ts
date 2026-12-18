// An Overview-only adaptation of tokenuse.app's animated contour surface.
// Each sample comes from the same screen coordinates used by the pin and
// keyboard inspector. The sky and folds move independently of the ridge.
import {
  AdditiveBlending, NormalBlending, BufferAttribute, BufferGeometry, DoubleSide,
  Mesh, OrthographicCamera, PlaneGeometry, Points, Scene, ShaderMaterial,
  Vector3, WebGLRenderer, DataTexture, RedFormat, FloatType, NearestFilter
} from 'three';
import { hexChannels } from './landscape';

const surface = /* glsl */ `
  uniform float phase;
  uniform sampler2D samples;
  uniform float count;
  uniform float padding;
  uniform float baseline;

  float sampleAt(float index) {
    float h = texture2D(samples, vec2((clamp(index,0.,count-1.)+.5)/count,.5)).r;
    return index < 0. || index >= count ? mix(baseline,h,.23) : h;
  }
  float ridgeAt(float x) {
    float bucket = (x-padding)/(1.-2.*padding)*count-.5;
    float i = floor(bucket);
    return mix(sampleAt(i),sampleAt(i+1.),smoothstep(0.,1.,fract(bucket)));
  }
  float heightAt(float x, float d) {
    float ridge=ridgeAt(x);
    float offset = d*(.079*sin(12.*x+3.*d+.55*sin(phase))+
                      .051*cos(21.*x-5.*d+.42*cos(phase)));
    float shifted=ridgeAt(x+offset*min(1.,9./count));
    float relief=sin(3.141593*d)*(.069*sin(16.*x-6.*d+phase)+
      .048*cos(27.*x+d*6.+sin(phase))+.022*sin(53.*x+d*12.+cos(phase)));
    return max(ridge, mix(mix(ridge,shifted,smoothstep(0.,.48,d)),1.02,d)+relief);
  }
`;

const colours = /* glsl */ `
  uniform bool light;
  uniform vec3 bg;
  uniform vec3 ramp[9];
  vec3 bgColor() { return bg; }
  vec3 tone(float t) {
    float f = (1.-clamp(t,0.,1.))*7.999;
    int i=int(f);
    return mix(ramp[i],ramp[i+1],fract(f));
  }
  float maskAt(vec2 p) {
    return (1.-smoothstep(.79,.985,p.y))*smoothstep(.06,.22,p.y);
  }
`;

const skyVertex =
  surface +
  /* glsl */ `
  varying vec2 p;
  varying float ridge;
  void main() {
    p = uv;
    ridge = heightAt(uv.x,0.);
    gl_Position = vec4(2.*uv.x-1.,1.-2.*uv.y,.99,1.);
  }
`;

const skyFragment =
  colours +
  /* glsl */ `
  varying vec2 p;
  varying float ridge;
  float bell(float x) { return exp(-x*x); }
  void main() {
    float warm=bell((p.x-.77)/.19)*bell((p.y-.42)/.29);
    float cool=bell((p.x-.58)/.32)*bell((p.y-.6)/.33);
    float glow=.2*bell((p.y-ridge)/.097)+.18*bell((p.y-ridge)/.023);
    vec3 sky=.075*(warm*tone(.76)+cool*tone(.32));
    vec3 color=tone(1.12-ridge);
    vec3 wash=light ? (color-1.)*(glow*.47+.05*warm+.05*cool) : sky+color*glow;
    gl_FragColor=vec4(bgColor()+maskAt(p)*wash,1.);
  }
`;

const mountainVertex =
  surface +
  /* glsl */ `
  varying vec3 point;
  varying float ridge;
  void main() {
    float h=heightAt(uv.x,uv.y);
    point=vec3(uv.x,h,uv.y);
    ridge=heightAt(uv.x,0.);
    gl_Position=vec4(2.*uv.x-1.,1.-2.*h,.9-1.8*uv.y,1.);
  }
`;

const mountainFragment =
  colours +
  /* glsl */ `
  varying vec3 point;
  varying float ridge;
  uniform float phase;
  uniform float density;
  float bell(float x) { return exp(-x*x); }
  void main() {
    float x=point.x, y=point.y, d=point.z;
    // Use screen-space derivatives to keep nearby strokes crisp while
    // gradually merging distant, subpixel contours into a single highlight.
    float row=d*54.;
    float spacing=1./max(.001,length(vec2(dFdx(row),dFdy(row))));
    float edge=1.-smoothstep(0.,9.*density,spacing);
    float lum=clamp((1.-y)*1.15+.045-.26*d+.06*cos(d*9.+x*11.)+.05*sin(d*19.+x*24.),0.,1.);
    float width=max(.68,density*.9);
    float dist=abs(fract(row+.5)-.5)*spacing/width;
    float stroke=bell(dist)*min(1.,.52+.44*lum+.17*edge+.085*sin(48.*x+8.*d+.5*cos(phase)));

    vec3 base=bg+tone(lum)*(.13+.22*lum+.135*edge);
    vec3 ink=tone(lum+.07+.025*edge)*(stroke+.08*bell(dist/3.));
    float glow=.2*bell((y-ridge)/.097)+.18*bell((y-ridge)/.023);
    vec3 shade = base+ink+tone(1.12-ridge)*glow;
    if(light) shade=mix(bg,tone(lum),clamp(.08+.15*lum+.19*edge+stroke+.4*glow,0.,1.));
    gl_FragColor=vec4(mix(bg,shade,maskAt(point.xy)),1.);
  }
`;

const dustVertex =
  surface +
  colours +
  /* glsl */ `
  uniform float density;
  varying vec4 tint;
  void main(){
    float x=position.x, a=position.z*6.283185;
    float age=fract(position.y+phase*(.17+.21*position.z));
    float wave=phase*1.6+a+x*14.;
    float lift=age*(.6+.4*age)*(.17+.15*position.z);
    vec2 p=vec2(x+.012*age*sin(wave),heightAt(x,0.)-.004-lift);
    gl_Position=vec4(2.*p.x-1.,1.-2.*p.y,.91,1.);
    gl_PointSize=max(1.,density*(2.+5.*position.z*position.z));
    float fade=smoothstep(0.,.09,age)*(1.-age);
    tint=vec4(tone(.55+.45*position.z),maskAt(p)*(.72+.22*sin(wave*2.))*fade);
  }
`;

const dustFragment = /* glsl */ `
  varying vec4 tint;
  void main() {
    vec2 v=gl_PointCoord-.5;
    gl_FragColor=vec4(tint.rgb,tint.a*exp(-23.*dot(v,v))*.65);
  }
`;

export function createOverviewScene(canvas: HTMLCanvasElement) {
  const context = canvas.getContext('webgl2', { antialias:true, powerPreference:'low-power' });
  if (!context) return null;
  const renderer = new WebGLRenderer({ canvas, context });
  let failed = false;
  renderer.debug.onShaderError = () => { failed = true };
  const camera = new OrthographicCamera(-1,1,1,-1);
  const scene = new Scene();
  const uniforms = {
    samples: {value: new DataTexture()}, count: {value: 1},
    padding: {value:0}, baseline: {value:1}, phase: {value:0}, density: {value:1},
    light: {value:false}, bg: {value:new Vector3()}, ramp: {value: [] as Vector3[]},
  };
  function sheet(rows:number, vertexShader:string, fragmentShader:string) {
    const mesh=new Mesh(new PlaneGeometry(1,1,2,rows),
      new ShaderMaterial({vertexShader,fragmentShader,uniforms,side:DoubleSide}));
    mesh.frustumCulled=false;
    scene.add(mesh);
    return mesh;
  }
  const sky=sheet(1,skyVertex,skyFragment);
  const terrain=sheet(72,mountainVertex,mountainFragment);
  const dust=new BufferGeometry();
  const particles=new Float32Array(3*3200);
  let seed=72;
  for(let i=0;i<particles.length;i++) particles[i]=(seed=(seed*16807)%2147483647)/2147483647;
  dust.setAttribute('position',new BufferAttribute(particles,3));
  const stars=new Points(dust,new ShaderMaterial({
    vertexShader:dustVertex,fragmentShader:dustFragment,uniforms,transparent:true,depthWrite:false
  }));
  stars.frustumCulled=false;
  scene.add(stars);
  return {
    update(points:{x:number;y:number}[],width:number,height:number,light:boolean) {
      const count=points.length;
      if (!count || count>Math.min(renderer.capabilities.maxTextureSize, 2048) || width<=52 || height<=225) return false;
      const style=getComputedStyle(canvas);
      const color=(s:string)=>new Vector3().fromArray(hexChannels(s)).divideScalar(255);
      uniforms.bg.value=color(style.getPropertyValue('--color-surface'));
      uniforms.ramp.value=style.getPropertyValue('--pulse-ramp').split(',').map(color);
      if(uniforms.ramp.value.length!==9) return false;
      uniforms.light.value=light;
      stars.material.blending=light ? NormalBlending : AdditiveBlending;
      uniforms.count.value=count;
      uniforms.padding.value=26/width;
      uniforms.baseline.value=1-49/height;
      uniforms.samples.value.dispose();
      const texture=new DataTexture(Float32Array.from(points,p=>p.y/height),count,1,RedFormat,FloatType);
      texture.minFilter=texture.magFilter=NearestFilter;
      texture.needsUpdate=true;
      uniforms.samples.value=texture;
      // Use an even number of segments per interval plus the two margins.
      // Every sample centre lands on a vertex, including the first and last.
      const perBucket=Math.max(2,2*Math.ceil(240/count));
      const segments=count*perBucket;
      for (const mesh of [sky,terrain]) {
        if (mesh.geometry.parameters.widthSegments!==segments+2) {
          mesh.geometry.dispose();
          mesh.geometry=new PlaneGeometry(1,1,segments+2,mesh===sky?1:72);
        }
        const uv=mesh.geometry.getAttribute('uv');
        for (let i=0;i<uv.count;i++) {
          const col=i%(segments+3);
          uv.setX(i, col===0?0:col===segments+2?1:(26+(col-1)*(width-52)/segments)/width);
        }
        uv.needsUpdate=true;
      }
      const density=Math.min(2,window.devicePixelRatio || 1,2200/width);
      renderer.setSize(Math.round(width*density),Math.round(height*density),false);
      uniforms.density.value=Math.min(1.5,density);
      return true;
    },
    draw(phase:number) {
      uniforms.phase.value=phase;
      renderer.render(scene,camera);
      return !failed && !context.isContextLost();
    },
    dispose() {
      for (const object of [sky,terrain,stars]) {
        object.geometry.dispose();
        object.material.dispose();
      }
      uniforms.samples.value.dispose();
      renderer.dispose();
    }
  };
}
