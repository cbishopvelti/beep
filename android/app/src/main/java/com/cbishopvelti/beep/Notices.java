package com.cbishopvelti.beep;

import android.app.Activity;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.os.Build;
import android.provider.Settings;
import android.util.Log;

/**
 * The "Beep test running" notification ({@link TestService}'s), for
 * Technical settings' row about it (src/ui/test_settings.rs, through
 * src/platform/android.rs): whether Android shows it ({@link #shown}), and
 * the row's button ({@link #allow}). The service runs, and the test beeps
 * with the screen off, either way: only the notification is hidden.
 */
public final class Notices {
    private Notices() {}

    private static final String TAG = "beep";
    private static final String PERMISSION = "android.permission.POST_NOTIFICATIONS";
    /** Where {@link #allow} keeps that it has asked once. */
    private static final String PREFS = "notices";
    private static final String ASKED = "asked";

    /**
     * Whether Android shows the app's notifications, and the test's channel
     * (once it's made) isn't turned off. From Android 13 it's off until the
     * app is allowed to post them.
     */
    public static boolean shown(Context context) {
        NotificationManager manager = context.getSystemService(NotificationManager.class);
        if (manager == null || !manager.areNotificationsEnabled()) {
            return false;
        }
        NotificationChannel channel = manager.getNotificationChannel(TestService.CHANNEL);
        return channel == null || channel.getImportance() != NotificationManager.IMPORTANCE_NONE;
    }

    /**
     * The row's button: the first time on Android 13 and later, while it
     * isn't allowed, Android's own question; after that (it won't ask
     * again once refused), or when it's allowed already, the app's
     * notification settings, where it's turned on or off.
     */
    public static void allow(final Activity activity) {
        activity.runOnUiThread(() -> {
            try {
                SharedPreferences prefs = activity.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
                boolean ask = Build.VERSION.SDK_INT >= 33
                        && activity.checkSelfPermission(PERMISSION) != PackageManager.PERMISSION_GRANTED
                        && (!prefs.getBoolean(ASKED, false)
                                || activity.shouldShowRequestPermissionRationale(PERMISSION));
                if (ask) {
                    prefs.edit().putBoolean(ASKED, true).apply();
                    activity.requestPermissions(new String[] {PERMISSION}, 3);
                    return;
                }
                Intent settings = new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                        .putExtra(Settings.EXTRA_APP_PACKAGE, activity.getPackageName());
                activity.startActivity(settings);
            } catch (RuntimeException e) {
                Log.w(TAG, "notifications: " + e);
            }
        });
    }
}
