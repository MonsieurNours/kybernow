package kn.banc;
import android.app.Activity; import android.os.*; import android.util.Log; import android.view.*; import java.util.*;
/** Reçoit une manette virtuelle (hid) et mesure évènement d'Android -> réception, avec ou sans lecture immédiate. */
public class Manette extends Activity {
  final List<double[]> stick=new ArrayList<>(), bouton=new ArrayList<>(); int events=0, samples=0; boolean direct; View v; int charge;
  public void onCreate(Bundle b){ super.onCreate(b); direct=getIntent().getBooleanExtra("direct",false); charge=getIntent().getIntExtra("charge",0);
    v=new View(this){ long n; protected void onDraw(android.graphics.Canvas c){ if(charge>0){ long e=System.nanoTime()+charge*1_000_000L; while(System.nanoTime()<e); } c.drawColor((n++%2==0)?0xff101010:0xff111111); if(charge>=0) invalidate(); } };
    v.setFocusable(true); v.setFocusableInTouchMode(true); setContentView(v); v.requestFocus();
    getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
    new Handler(Looper.getMainLooper()).postDelayed(this::fin, getIntent().getIntExtra("secs",12)*1000L); }
  public void onAttachedToWindow(){ super.onAttachedToWindow(); if(direct && Build.VERSION.SDK_INT>=30) v.requestUnbufferedDispatch(InputDevice.SOURCE_CLASS_JOYSTICK);
    Log.i("BANC","pret direct="+direct+" charge="+charge); }
  public boolean dispatchGenericMotionEvent(MotionEvent e){ if(!e.isFromSource(InputDevice.SOURCE_JOYSTICK)) return super.dispatchGenericMotionEvent(e);
    double now=System.nanoTime()/1e6; events++; int h=e.getHistorySize(); samples+=h+1; double old=h>0?e.getHistoricalEventTime(0):e.getEventTime();
    stick.add(new double[]{now-e.getEventTime(), now-old, h}); return true; }
  public boolean dispatchKeyEvent(KeyEvent e){ if(!KeyEvent.isGamepadButton(e.getKeyCode())) return super.dispatchKeyEvent(e); if(e.getRepeatCount()==0) bouton.add(new double[]{System.nanoTime()/1e6-e.getEventTime()}); return true; }
  static String q(List<double[]> l,int i){ if(l.isEmpty()) return "-"; double[] a=l.stream().mapToDouble(x->x[i]).sorted().toArray(); return String.format(Locale.US,"med %.1f p95 %.1f max %.1f",a[a.length/2],a[(int)(a.length*.95)],a[a.length-1]); }
  void fin(){ Log.i("BANC","Android "+Build.VERSION.RELEASE+" direct="+direct+" charge="+charge+" ms/image | stick: "+events+" lots, "+samples+" valeurs ; derniere valeur "+q(stick,0)+" ; plus ancienne du lot "+q(stick,1)+" | bouton: "+bouton.size()+" ; "+q(bouton,0)+" FIN"); finish(); }
}
