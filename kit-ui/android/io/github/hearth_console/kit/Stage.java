package io.github.hearth_console.kit;

import android.app.Activity;
import android.app.UiModeManager;
import android.content.ComponentCallbacks;
import android.content.Context;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.graphics.Insets;
import android.os.Build;
import android.view.DisplayCutout;
import android.view.View;
import android.view.WindowInsets;

/** How an application is on the screen of a phone, of a tablet or of a television. */
public final class Stage {
    /** Android calls tablets the screens whose sides all have so many points. */
    private static final int LEAST_OF_A_TABLET = 600;

    private static boolean plays = false;

    private Stage() {}

    /** To call as the activity is created, before Qt. */
    public static void prepare(Activity activity) {
        turn(activity, false);
        activity.getWindow().getDecorView().setOnApplyWindowInsetsListener((view, insets) -> {
            tell(view, insets);
            return view.onApplyWindowInsets(insets);
        });
        // A phone that unfolds becomes a tablet.
        activity.registerComponentCallbacks(new ComponentCallbacks() {
            @Override
            public void onConfigurationChanged(Configuration configuration) {
                turn(activity, plays);
            }

            @Override
            public void onLowMemory() {}
        });
    }

    /** Whether it is used by touch, and not from afar. */
    static boolean isHandheld(Context context) {
        final UiModeManager modes = context.getSystemService(UiModeManager.class);
        final PackageManager device = context.getPackageManager();
        // Some boxes only say one of these.
        return modes.getCurrentModeType() != Configuration.UI_MODE_TYPE_TELEVISION
                && !device.hasSystemFeature(PackageManager.FEATURE_LEANBACK)
                && device.hasSystemFeature(PackageManager.FEATURE_TOUCHSCREEN);
    }

    /**
     * Lets the screen turn as it is held. The pages of a phone are upright, and
     * what it plays lies down.
     */
    static void turn(Activity activity, boolean plays) {
        Stage.plays = plays;
        activity.setRequestedOrientation(orientation(activity));
    }

    private static int orientation(Activity activity) {
        final boolean isTablet =
                activity.getResources().getConfiguration().smallestScreenWidthDp >= LEAST_OF_A_TABLET;
        if (!isHandheld(activity)) {
            return ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE;
        }
        if (isTablet) {
            return ActivityInfo.SCREEN_ORIENTATION_FULL_USER;
        }
        return plays ? ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE : ActivityInfo.SCREEN_ORIENTATION_PORTRAIT;
    }

    private static void tell(View view, WindowInsets insets) {
        final float density = view.getResources().getDisplayMetrics().density;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            final Insets taken =
                    insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            changed(taken.left / density, taken.top / density, taken.right / density, taken.bottom / density);
            return;
        }
        final DisplayCutout cutout = insets.getDisplayCutout();
        // They are still counted while they are hidden.
        final boolean hasBars =
                (view.getWindowSystemUiVisibility() & View.SYSTEM_UI_FLAG_HIDE_NAVIGATION) == 0;
        final int left = cutout != null ? cutout.getSafeInsetLeft() : 0;
        final int top = cutout != null ? cutout.getSafeInsetTop() : 0;
        final int right = cutout != null ? cutout.getSafeInsetRight() : 0;
        final int bottom = cutout != null ? cutout.getSafeInsetBottom() : 0;
        changed(
                Math.max(left, hasBars ? insets.getSystemWindowInsetLeft() : 0) / density,
                Math.max(top, hasBars ? insets.getSystemWindowInsetTop() : 0) / density,
                Math.max(right, hasBars ? insets.getSystemWindowInsetRight() : 0) / density,
                Math.max(bottom, hasBars ? insets.getSystemWindowInsetBottom() : 0) / density);
    }

    /** What the system has over each side: see {@code kit-ui/src/safe_area.rs}. */
    private static native void changed(float left, float top, float right, float bottom);
}
