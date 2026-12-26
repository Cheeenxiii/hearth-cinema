package io.github.hearth_console.kit;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.provider.Settings;

/** One that the system asks the owner of the device for: see {@link HearthActivity#permission}. */
public final class Permission {
    private final Activity activity;
    private final String name;
    private final int request;
    /** The system still asked them, though they had refused it. */
    private boolean asksAgain;
    /** Remembers, by its name, that its owner has refused it, once at least. */
    private final SharedPreferences refused;

    Permission(Activity activity, String name, int request) {
        this.activity = activity;
        this.name = name;
        this.request = request;
        refused = activity.getPreferences(Context.MODE_PRIVATE);
    }

    boolean is(String name) {
        return this.name.equals(name);
    }

    public boolean isGiven() {
        return activity.checkSelfPermission(name) == PackageManager.PERMISSION_GRANTED;
    }

    /** Has the system ask its owner, or show them what they answered. */
    public void ask() {
        if (isGiven()) {
            showAnswers();
        } else {
            asksAgain = isRefusedOnce();
            activity.requestPermissions(new String[] {name}, request);
        }
    }

    /** Once the system has asked. */
    void takeAnswer(int[] results) {
        final boolean isRefused = results.length > 0 && results[0] == PackageManager.PERMISSION_DENIED;
        if (isRefusedOnce()) {
            refused.edit().putBoolean(name, true).apply();
        } else if (isRefused && !asksAgain && refused.getBoolean(name, false)) {
            // The system did not ask: its owner has told it not to any more. It
            // answers the same when they have only gone back from its question.
            showAnswers();
        }
    }

    /** Not once they told the system not to ask any more. */
    private boolean isRefusedOnce() {
        return activity.shouldShowRequestPermissionRationale(name);
    }

    private void showAnswers() {
        activity.startActivity(page(activity, Settings.ACTION_APPLICATION_DETAILS_SETTINGS));
    }

    /** That of the application, among the settings of the system. */
    static Intent page(Activity activity, String action) {
        return new Intent(action, Uri.fromParts("package", activity.getPackageName(), null));
    }
}
