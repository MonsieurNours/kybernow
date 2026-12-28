package kn.banc;
import android.app.Activity; import android.os.*; import android.util.Log; import android.view.*; import java.util.*; import java.util.concurrent.locks.*;
/**
 * L'ordinateur demande des vibrations pendant qu'on joue. « avant » : jouées dès leur arrivée, sous le verrou que les
 * boutons prennent pour partir (kynput), un moteur au repos relancé 1 ms. « apres » : fil à part (l'app : model/Rumble.kt), le dernier ordre
 * remplace ceux qui attendent, un écart entre deux ordres, rien pour un moteur au repos. « sans » : aucune vibration.
 */
public class Vibre extends Activity {
  final ReentrantLock envoi=new ReentrantLock(); final List<double[]> b=Collections.synchronizedList(new ArrayList<>()); final List<Double> ecrit=Collections.synchronizedList(new ArrayList<>());
  volatile boolean fin; String mode; int parSeconde, espace; volatile int device=-1; int demandes; final Object att=new Object(); int[] attente;
  public void onCreate(Bundle x){ super.onCreate(x); mode=getIntent().getStringExtra("mode"); parSeconde=getIntent().getIntExtra("hz",60); espace=getIntent().getIntExtra("espace",40);
    View v=new View(this); v.setFocusable(true); v.setFocusableInTouchMode(true); setContentView(v); v.requestFocus(); getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
    v.addOnAttachStateChangeListener(new View.OnAttachStateChangeListener(){ public void onViewAttachedToWindow(View w){ if(Build.VERSION.SDK_INT>=30) w.requestUnbufferedDispatch(InputDevice.SOURCE_CLASS_JOYSTICK); } public void onViewDetachedFromWindow(View w){} });
    if(!mode.equals("sans")) new Thread(this::reseau,"reseau").start(); if(mode.equals("apres")) new Thread(this::vibreur,"vibreur").start();
    new Handler(Looper.getMainLooper()).postDelayed(this::bilan, getIntent().getIntExtra("secs",8)*1000L); }
  void joue(int grand,int petit,boolean ancien){ InputDevice d=InputDevice.getDevice(device); if(d==null) return; double t=System.nanoTime()/1e6;
    if(Build.VERSION.SDK_INT>=31){ VibratorManager m=d.getVibratorManager(); int[] ids=m.getVibratorIds(); if(ids.length==0) return;
      CombinedVibration.ParallelCombination c=CombinedVibration.startParallel(); int[] f={grand,petit}; int n=0;
      for(int i=0;i<Math.min(2,ids.length);i++){ if(f[i]>0){ c.addVibrator(ids[i],VibrationEffect.createOneShot(5000,f[i])); n++; } else if(ancien){ c.addVibrator(ids[i],VibrationEffect.createOneShot(1,1)); n++; } }
      if(grand==0&&petit==0) m.cancel(); else m.vibrate(c.combine());
    } else { Vibrator v=d.getVibrator(); int a=Math.max(grand,petit); if(a==0) v.cancel(); else v.vibrate(VibrationEffect.createOneShot(5000,a)); }
    ecrit.add(System.nanoTime()/1e6-t); }
  void reseau(){ int i=0; long t0=System.nanoTime(); while(!fin){ i++; long due=t0+i*1_000_000_000L/parSeconde; long w=due-System.nanoTime(); if(w>0) LockSupport.parkNanos(w); if(device<0) continue;
      int g=80+(int)(60*Math.sin(i*.2)); demandes++;
      if(mode.equals("avant")){ envoi.lock(); try{ joue(g,0,true); } finally{ envoi.unlock(); } }
      else { envoi.lock(); try{ synchronized(att){ attente=new int[]{g,0}; att.notify(); } } finally{ envoi.unlock(); } } } }
  void vibreur(){ long der=0; while(!fin){ int[] o; synchronized(att){ try{ if(attente==null){ att.wait(50); if(attente==null) continue; } }catch(InterruptedException e){} } long w=der+espace*1_000_000L-System.nanoTime(); if(w>0) LockSupport.parkNanos(w); synchronized(att){ o=attente; attente=null; } if(o==null) continue; der=System.nanoTime(); joue(o[0],o[1],false); } }
  public boolean dispatchGenericMotionEvent(MotionEvent e){ if(e.isFromSource(InputDevice.SOURCE_JOYSTICK)){ device=e.getDeviceId(); return true; } return super.dispatchGenericMotionEvent(e); }
  public boolean dispatchKeyEvent(KeyEvent e){ if(!KeyEvent.isGamepadButton(e.getKeyCode())) return super.dispatchKeyEvent(e); if(e.getRepeatCount()>0) return true; device=e.getDeviceId(); double r=System.nanoTime()/1e6; envoi.lock(); envoi.unlock(); b.add(new double[]{r-e.getEventTime(),System.nanoTime()/1e6-e.getEventTime()}); return true; }
  static String q(double[] a){ if(a.length==0) return "-"; Arrays.sort(a); return String.format(Locale.US,"med %.1f p95 %.1f max %.1f",a[a.length/2],a[(int)(a.length*.95)],a[a.length-1]); }
  void bilan(){ fin=true; Log.i("BANC","Android "+Build.VERSION.RELEASE+" "+mode+(mode.equals("apres")?" "+espace+" ms":"")+" | bouton recu "+q(b.stream().mapToDouble(x->x[0]).toArray())+" ; parti "+q(b.stream().mapToDouble(x->x[1]).toArray())+" ("+b.size()+") | vibrations demandees "+demandes+", jouees "+ecrit.size()+", appel "+q(ecrit.stream().mapToDouble(x->x).toArray())+" FIN"); finish(); }
}
