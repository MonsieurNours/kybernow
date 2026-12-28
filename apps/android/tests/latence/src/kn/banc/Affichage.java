package kn.banc;
import android.app.Activity; import android.media.*; import android.os.*; import android.util.Log; import android.view.*;
import java.io.*; import java.util.*; import java.util.concurrent.*; import java.nio.ByteBuffer;
/** Décode une mire à la cadence voulue et la rend comme l'app (jni/src/video.rs, `drain`), selon trois modes : « avant » (tout, dans l'ordre), « date » (chaque image datée de maintenant, essayé puis écarté), « purge » (n images sautées une fois) et « regle » (celle de l'app, jni/src/pacing.rs). */
public class Affichage extends Activity implements SurfaceHolder.Callback {
  static final String T = "BANC";
  String mode; double hz; int secs; int stallEvery, stallMs, gigue; int vues, sauts; long vu; volatile boolean ecran=true; boolean tele;
  public void onCreate(Bundle b) { super.onCreate(b);
    Bundle x = getIntent().getExtras(); mode = x.getString("mode","avant"); hz = x.getInt("mhz",60000)/1000.0; secs = x.getInt("secs",20);
    stallEvery = x.getInt("stallEvery",0); stallMs = x.getInt("stallMs",0); gigue = x.getInt("gigue",0); sauts = x.getInt("sauts",6); tele = getPackageManager().hasSystemFeature("android.software.leanback");
    if(mode.equals("regle")) balayages();
    getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
    SurfaceView v = new SurfaceView(this); setContentView(v); v.getHolder().addCallback(this); }
  public void surfaceChanged(SurfaceHolder h,int f,int w,int hh){} public void surfaceDestroyed(SurfaceHolder h){}
  public void surfaceCreated(SurfaceHolder h) { new Thread(() -> { try { run(h.getSurface()); } catch (Throwable e) { Log.e(T,"echec",e); } finish(); }).start(); }
  /** Comme VsyncClock : un balayage par seconde, et la période entre deux. */
  void balayages() { Choreographer.getInstance().postFrameCallback(ns -> { Display d=getWindowManager().getDefaultDisplay(); if(vu!=0){ double nom=1e9/d.getRefreshRate(); long n=Math.round((ns-vu)/nom); double p=(ns-vu)/(double)n; if(Math.abs(p-nom)<nom*.005) Regle.ecran(ns-d.getAppVsyncOffsetNanos(),p,tele); }
    vu=ns; if(ecran) new Handler(Looper.getMainLooper()).postDelayed(this::balayages,1000); }); }
  static List<byte[]> split(byte[] d) { // une image par AUD
    List<byte[]> out = new ArrayList<>(); int start=-1;
    for (int i=0;i+4<d.length;i++) if (d[i]==0&&d[i+1]==0&&d[i+2]==0&&d[i+3]==1&&(d[i+4]&31)==9) { if(start>=0) out.add(Arrays.copyOfRange(d,start,i)); start=i; }
    out.add(Arrays.copyOfRange(d,start,d.length)); return out; }
  void run(Surface s) throws Exception {
    InputStream in = getAssets().open("mire.h264"); ByteArrayOutputStream bo = new ByteArrayOutputStream(); byte[] buf=new byte[65536]; int n; while((n=in.read(buf))>0) bo.write(buf,0,n);
    List<byte[]> au = split(bo.toByteArray());
    MediaFormat f = MediaFormat.createVideoFormat("video/avc",1280,720); f.setInteger("low-latency",1); f.setInteger("priority",0);
    MediaCodec c = MediaCodec.createDecoderByType("video/avc");
    ConcurrentHashMap<Long,long[]> t = new ConcurrentHashMap<>(); // pts -> {envoi, decodee, montree}
    c.configure(f,s,null,0);
    c.start();
    long base = 0; // la Station part de zéro (« using clock ZeroedOrigin »)
    final boolean[] stop={false}; int[] sat={0}, skipped={0};
    Thread out = new Thread(()->{ MediaCodec.BufferInfo bi=new MediaCodec.BufferInfo();
      while(!stop[0]) { int last=-1; long lpts=0; long to=20000;
        while(true){ int i=c.dequeueOutputBuffer(bi,to); if(i>=0){ if(last>=0){ c.releaseOutputBuffer(last,false); skipped[0]++; t.remove(lpts);} last=i; lpts=bi.presentationTimeUs; to=0; } else if(i==MediaCodec.INFO_TRY_AGAIN_LATER) break; }
        if(last<0) continue; long now=System.nanoTime(); long[] a=t.get(lpts); if(a!=null) a[1]=now;
        if(mode.equals("date")) { long ts=System.nanoTime(); if(a!=null) a[3]=ts; c.releaseOutputBuffer(last,ts); } else if(mode.equals("regle") && !Regle.montrer(System.nanoTime())) { if(a!=null) a[3]=-1; c.releaseOutputBuffer(last,false); } else if(mode.equals("purge") && (vues++)>=300 && vues<=300+sauts) { if(a!=null) a[3]=-1; c.releaseOutputBuffer(last,false); } else c.releaseOutputBuffer(last,true); } });
    out.start();
    long t0=System.nanoTime()+200_000_000L; int total=(int)(secs*hz); long[] pts=new long[total];
    Random hasard=new Random(7);
    for(int k=0;k<total;k++){ long due=t0+(long)(k*1e9/hz);
      if(stallEvery>0) { long at=(due-t0)/1_000_000L; long ph=at%stallEvery; if(at>=stallEvery && ph<stallMs) due+= (stallMs-ph)*1_000_000L; }
      if(gigue>0) due+=(long)(hasard.nextDouble()*2e6*gigue);
      long w=due-System.nanoTime(); if(w>0) Thread.sleep(w/1_000_000L,(int)(w%1_000_000L));
      pts[k]=base+(long)(k*1e6/hz); int i=c.dequeueInputBuffer(40000);
      if(i<0){ sat[0]++; pts[k]=-1; continue; }
      ByteBuffer bb=c.getInputBuffer(i); bb.clear(); byte[] d=au.get(k%au.size()); bb.put(d); t.put(pts[k],new long[]{System.nanoTime(),0,0,0}); c.queueInputBuffer(i,0,d.length,pts[k],0); }
    Thread.sleep(1000); stop[0]=true; ecran=false; out.join();
    try(PrintWriter w=new PrintWriter(new File(getExternalFilesDir(null),"images.txt"))){ for(int k=0;k<total;k++){ long[] a=pts[k]<0?null:t.get(pts[k]); if(a!=null) w.println(k+" "+pts[k]*1000+" "+a[0]+" "+a[1]+" "+(a.length>3?a[3]:0)); } }
    Log.i(T,"decodeur sature "+sat[0]+", remplacees avant rendu "+skipped[0]+" FIN "+getIntent().getStringExtra("essai")); c.stop(); c.release(); }
}
