package com.cbishopvelti.beep;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;
import android.os.PowerManager;
import android.util.Log;

/**
 * Keeps the phone's test going with the screen off or the app in the
 * background: a foreground service (media playback: the beeps), with its
 * notification, holding a partial wake lock, so the process isn't frozen
 * and the CPU keeps running for src/platform/mod.rs's test clock, which
 * plays the cues when the UI's frames stop. {@link Beeper#screen} starts
 * it as a test starts counting down ({@link #start}) and stops it as the
 * test ends ({@link #stop}). Swiping the app away in Recents while it
 * runs stops the test, the watch's too ({@link #onTaskRemoved}): without
 * this service the phone may end the process at once on a swipe, and the
 * watch, hearing nothing more, would run the test on alone.
 */
public final class TestService extends Service {
    private static final String TAG = "beep";
    /** Its notification channel (Notices reads it). */
    static final String CHANNEL = "test";
    /** Not WatchService's (2). */
    private static final int NOTIFICATION = 3;
    /** Longer than any test (level 21 ends inside 25 minutes), in case it's never stopped. */
    private static final long HOLD_MS = 60 * 60 * 1000L;

    private PowerManager.WakeLock lock;

    static {
        System.loadLibrary("beep_android");
    }

    /**
     * The app was swiped away in Recents: Rust stops the test, the watch's
     * too (crate::platform::closing), so the watch doesn't run on alone.
     */
    private static native void nativeClosing();

    /** Starts it (from the app on screen: Android refuses it from the background). */
    static void start(Context context) {
        try {
            context.startForegroundService(new Intent(context, TestService.class));
        } catch (RuntimeException e) {
            Log.w(TAG, "test service: " + e);
        }
    }

    static void stop(Context context) {
        try {
            context.stopService(new Intent(context, TestService.class));
        } catch (RuntimeException e) {
            Log.w(TAG, "test service: " + e);
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        try {
            Notification n = notification();
            if (Build.VERSION.SDK_INT >= 29) {
                startForeground(NOTIFICATION, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
            } else {
                startForeground(NOTIFICATION, n);
            }
        } catch (RuntimeException e) {
            // Android refused the foreground (started from the background):
            // the test beeps while the app is on screen, as before.
            Log.w(TAG, "test service: " + e);
            stopSelf();
            return START_NOT_STICKY;
        }
        if (lock == null) {
            PowerManager power = (PowerManager) getSystemService(Context.POWER_SERVICE);
            if (power != null) {
                lock = power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "beep:test");
                lock.setReferenceCounted(false);
                lock.acquire(HOLD_MS);
            }
        }
        // Not started again if Android kills it: the process went with it.
        return START_NOT_STICKY;
    }

    @Override
    public void onTaskRemoved(Intent rootIntent) {
        try {
            nativeClosing();
        } catch (Throwable t) {
            Log.w(TAG, "test service: closing: " + t);
        }
        stopSelf();
        super.onTaskRemoved(rootIntent);
    }

    @Override
    public void onDestroy() {
        if (lock != null) {
            if (lock.isHeld()) {
                lock.release();
            }
            lock = null;
        }
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    /** "Beep test running", quiet, opening the app when tapped. */
    private Notification notification() {
        NotificationManager manager = getSystemService(NotificationManager.class);
        if (manager != null) {
            NotificationChannel channel =
                    new NotificationChannel(CHANNEL, "Test running", NotificationManager.IMPORTANCE_LOW);
            channel.setShowBadge(false);
            manager.createNotificationChannel(channel);
        }
        Intent open = new Intent(this, MainActivity.class)
                .setAction(Intent.ACTION_MAIN)
                .addCategory(Intent.CATEGORY_LAUNCHER)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED);
        PendingIntent tap = PendingIntent.getActivity(
                this, 0, open, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        return new Notification.Builder(this, CHANNEL)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle("Beep test running")
                .setContentText("It beeps with the screen off too.")
                .setContentIntent(tap)
                .setOngoing(true)
                .setCategory(Notification.CATEGORY_SERVICE)
                .build();
    }
}
