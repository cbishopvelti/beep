package com.cbishopvelti.beep;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;

/**
 * Opened by the page a server's Phones page QR code leads to, when the
 * phone's camera read it (beep://link?code=...&server=...): hands the link
 * to Rust, which signs in with it, and brings the app up.
 */
public final class LinkActivity extends Activity {
    static {
        System.loadLibrary("beep_android");
    }

    private native void nativeLink(android.content.Context context, String url);

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Uri data = getIntent().getData();
        if (data != null) {
            nativeLink(this, data.toString());
        }
        Intent open = new Intent(this, MainActivity.class);
        open.addFlags(Intent.FLAG_ACTIVITY_REORDER_TO_FRONT | Intent.FLAG_ACTIVITY_NEW_TASK);
        startActivity(open);
        finish();
    }
}
