package com.cbishopvelti.beep;

import android.app.Service;
import android.content.Intent;
import android.os.IBinder;

/**
 * Keeps the app running while a test counts down or runs: a foreground
 * service, with its notification, started and stopped by Rust
 * (keep_running in src/platform/android.rs). Without it, swiping the app
 * away in Recents can end the process at once, and the watch, which hears
 * nothing more, runs the test on alone. With it, Android tells the service
 * the app's task was removed (and MainActivity finishes), and Rust stops
 * the test, the watch's too, before the process ends.
 */
public final class TestService extends Service {
    static {
        System.loadLibrary("beep_android");
    }

    private native void nativeStarted(Service service);

    private native void nativeClosing();

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        nativeStarted(this);
        // Not started again after the process ends: the test ended with it.
        return START_NOT_STICKY;
    }

    @Override
    public void onTaskRemoved(Intent rootIntent) {
        nativeClosing();
        stopSelf();
        super.onTaskRemoved(rootIntent);
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
