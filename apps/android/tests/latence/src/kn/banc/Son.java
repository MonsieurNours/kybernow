package kn.banc;
import android.app.Activity; import android.media.*; import android.os.*; import android.util.Log; import java.util.*;
/** Retard de la sortie du son par AudioTrack, en stéréo (deux fois : la première suit un changement de voie) puis en 7.1 : du silence, 2,5 s par essai. */
public class Son extends Activity {
  public void onCreate(Bundle b){ super.onCreate(b); new Thread(()->{ for(int ch:new int[]{2,2,8}) try{ essai(ch); }catch(Throwable t){ Log.i("BANC","SON "+ch+" voies refuse "+t); } finish(); }).start(); }
  void essai(int ch) throws Exception { int ms=20, o=ch*4;
    AudioFormat f=new AudioFormat.Builder().setSampleRate(48000).setEncoding(AudioFormat.ENCODING_PCM_FLOAT).setChannelMask(ch==2?AudioFormat.CHANNEL_OUT_STEREO:AudioFormat.CHANNEL_OUT_7POINT1_SURROUND).build();
    AudioAttributes a=new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_GAME).setContentType(AudioAttributes.CONTENT_TYPE_MOVIE).build();
    AudioTrack t=new AudioTrack.Builder().setAudioFormat(f).setAudioAttributes(a).setPerformanceMode(AudioTrack.PERFORMANCE_MODE_LOW_LATENCY).setBufferSizeInBytes(48*ms*o).build();
    float[] z=new float[240*ch]; t.play(); long ecrit=0, fin=System.nanoTime()+2_500_000_000L; while(System.nanoTime()<fin){ int n=t.write(z,0,z.length,AudioTrack.WRITE_BLOCKING)/ch; if(n<=0) break; ecrit+=n; }
    AudioTimestamp ts=new AudioTimestamp(); boolean ok=t.getTimestamp(ts); double r=(ecrit-ts.framePosition)*1000.0/48000-(System.nanoTime()-ts.nanoTime)/1e6;
    Log.i("BANC",String.format(Locale.US,"SON %d voies : retard %s%.0f ms, tampon %d images, mode obtenu %d, coupures %d",ch,ok?"":"?",r,t.getBufferSizeInFrames(),t.getPerformanceMode(),t.getUnderrunCount())); t.stop(); t.release(); Thread.sleep(300); }
}
