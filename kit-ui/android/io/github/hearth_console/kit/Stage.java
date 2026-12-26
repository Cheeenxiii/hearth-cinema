package io.github.hearth_console.kit;

import android.app.Activity;
import android.app.UiModeManager;
import android.content.ComponentCallbacks;
import android.content.Context;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.graphics.Insets;
import android.graphics.Rect;
import android.os.Build;
import android.util.DisplayMetrics;
import android.view.Display;
import android.view.DisplayCutout;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowManager;

/** How an application is on the screen of a phone, of a tablet or of a television. */
public final class Stage {
    /** Android calls tablets the screens whose sides all have so many points. */
    private static final int LEAST_OF_A_TABLET = 600;

    /** What an application shows: the numbers are those of {@code kit-ui/cpp/stage.h}. */
    private static final int PAGES = 0;
    private static final int FILM = 1;

    private static int scene = PAGES;

    private Stage() {}

    /** To call as the activity is created, before Qt. */
    public static void prepare(Activity activity) {
        turn(activity, PAGES);
        activity.getWindow().getDecorView().setOnApplyWindowInsetsListener((view, insets) -> {
            tell(view, insets);
            return view.onApplyWindowInsets(insets);
        });
        // A phone that unfolds becomes a tablet.
        activity.registerComponentCallbacks(new ComponentCallbacks() {
            @Override
            public void onConfigurationChanged(Configuration configuration) {
                turn(activity, scene);
            }

            @Override
            public void onLowMemory() {}
        });
    }

    /** Whether it is used by touch, and not from afar. */
    public static boolean isHandheld(Context context) {
        final UiModeManager modes = context.getSystemService(UiModeManager.class);
        final PackageManager device = context.getPackageManager();
        // Some boxes only say one of these.
        return modes.getCurrentModeType() != Configuration.UI_MODE_TYPE_TELEVISION
                && !device.hasSystemFeature(PackageManager.FEATURE_LEANBACK)
                && device.hasSystemFeature(PackageManager.FEATURE_TOUCHSCREEN);
    }

    /**
     * Lets the screen turn as it is held. The pages of a phone are upright, and
     * its films lie down.
     */
    static void turn(Activity activity, int scene) {
        Stage.scene = scene;
        activity.setRequestedOrientation(orientation(activity));
        final WindowManager.LayoutParams wishes = activity.getWindow().getAttributes();
        wishes.preferredRefreshRate = refreshRate(activity);
        activity.getWindow().setAttributes(wishes);
    }

    /**
     * How many pictures a second the screen should show: 0 leaves it to Android.
     * Some devices keep an application that does not ask at half of what they can do,
     * which a list shows under the finger.
     */
    private static float refreshRate(Activity activity) {
        if (scene != PAGES || !isHandheld(activity)) {
            return 0;
        }
        final Display display = activity.getWindowManager().getDefaultDisplay();
        final Display.Mode now = display.getMode();
        float most = 0;
        for (Display.Mode mode : display.getSupportedModes()) {
            if (mode.getPhysicalWidth() == now.getPhysicalWidth()
                    && mode.getPhysicalHeight() == now.getPhysicalHeight()) {
                most = Math.max(most, mode.getRefreshRate());
            }
        }
        return most;
    }

    private static int orientation(Activity activity) {
        final boolean isTablet = smallestWidth(activity) >= LEAST_OF_A_TABLET;
        if (!isHandheld(activity)) {
            return ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE;
        }
        if (isTablet) {
            return ActivityInfo.SCREEN_ORIENTATION_FULL_USER;
        }
        switch (scene) {
            case PAGES:
                return ActivityInfo.SCREEN_ORIENTATION_PORTRAIT;
            case FILM:
                return ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE;
            default:
                return ActivityInfo.SCREEN_ORIENTATION_FULL_USER;
        }
    }

    /**
     * The shortest side of the screen, in points: that of the window says nothing
     * while it is a small one over other applications.
     */
    private static float smallestWidth(Activity activity) {
        final int width;
        final int height;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            final Rect bounds = activity.getWindowManager().getMaximumWindowMetrics().getBounds();
            width = bounds.width();
            height = bounds.height();
        } else {
            final DisplayMetrics screen = new DisplayMetrics();
            activity.getWindowManager().getDefaultDisplay().getRealMetrics(screen);
            width = screen.widthPixels;
            height = screen.heightPixels;
        }
        return Math.min(width, height) / activity.getResources().getDisplayMetrics().density;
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
