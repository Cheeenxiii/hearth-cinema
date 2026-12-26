package io.github.hearth_console.kit;

import android.app.Notification;
import android.app.NotificationManager;
import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;

/** What keeps the copies going before Android 14: see {@link Transfers}. */
public final class TransferService extends Service {
    private static final String TAG = "hearth:downloads";

    private final Handler handler = new Handler(Looper.getMainLooper());

    private final Runnable watch = new Runnable() {
        @Override
        public void run() {
            final Notification told = Transfers.notification(TransferService.this);
            if (told == null) {
                stopSelf();
                return;
            }
            getSystemService(NotificationManager.class).notify(Transfers.ID, told);
            handler.postDelayed(this, 1000);
        }
    };

    private PowerManager.WakeLock awake;
    private WifiManager.WifiLock connected;

    /** The screen goes off without them. */
    @Override
    public void onCreate() {
        awake = getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, TAG);
        awake.acquire();
        connected = getApplicationContext()
                .getSystemService(WifiManager.class)
                .createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, TAG);
        connected.acquire();
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int start) {
        final boolean isLoaded = Transfers.load(this);
        final Notification told = Transfers.starting(this);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(Transfers.ID, told, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
        } else {
            startForeground(Transfers.ID, told);
        }
        handler.removeCallbacks(watch);
        if (isLoaded) {
            handler.postDelayed(watch, 1000);
        } else {
            stopSelf();
        }
        // The system starts it again if it ends the process.
        return START_STICKY;
    }

    @Override
    public void onDestroy() {
        handler.removeCallbacks(watch);
        connected.release();
        awake.release();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
