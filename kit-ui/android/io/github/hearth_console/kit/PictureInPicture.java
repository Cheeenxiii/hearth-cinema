package io.github.hearth_console.kit;

import android.app.Activity;
import android.app.PendingIntent;
import android.app.PictureInPictureParams;
import android.app.RemoteAction;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.drawable.Icon;
import android.os.Build;
import android.util.Rational;
import android.view.KeyEvent;

import java.util.ArrayList;
import java.util.List;

/**
 * The small window over the other applications, where what plays goes on once the
 * viewer leaves the application.
 */
public final class PictureInPicture {
    /** What there is to show: the numbers are those of {@code kit-ui/cpp/stage.h}. */
    private static final int NOTHING = 0;

    private static final int PLAYING = 1;

    /** The shapes that Android takes, the width over the height. */
    private static final double NARROWEST = 0.42;

    private static final double WIDEST = 2.38;

    private static int playback = NOTHING;
    private static Rational shape;

    private PictureInPicture() {}

    /** For {@code kit-ui/cpp/stage_android.cpp}, on the thread of the activity. */
    static void offer(Activity activity, int offered, double ratio) {
        final boolean isPossible = Stage.isHandheld(activity)
                && activity.getPackageManager().hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE);
        final Rational shaped = new Rational((int) Math.round(Math.max(NARROWEST, Math.min(WIDEST, ratio)) * 1000), 1000);
        if (!isPossible || offered == playback && shaped.equals(shape)) {
            return;
        }
        playback = offered;
        shape = shaped;
        // Nothing but what plays fits in the small window.
        if (offered == NOTHING && activity.isInPictureInPictureMode()) {
            activity.moveTaskToBack(true);
        }
        activity.setPictureInPictureParams(wishes(activity));
    }

    /** The viewer leaves the application: newer systems open the window by themselves. */
    static void leave(Activity activity) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S && playback == PLAYING) {
            activity.enterPictureInPictureMode(wishes(activity));
        }
    }

    private static PictureInPictureParams wishes(Context context) {
        final List<RemoteAction> actions = new ArrayList<>();
        if (playback == PLAYING) {
            actions.add(action(context, KeyEvent.KEYCODE_MEDIA_PAUSE, "picture_in_picture_pause"));
        } else if (playback != NOTHING) {
            actions.add(action(context, KeyEvent.KEYCODE_MEDIA_PLAY, "picture_in_picture_play"));
        }
        final PictureInPictureParams.Builder wishes =
                new PictureInPictureParams.Builder().setAspectRatio(shape).setActions(actions);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            wishes.setAutoEnterEnabled(playback == PLAYING);
        }
        return wishes.build();
    }

    /** A button of the window, which presses this key: its picture and its words are named alike. */
    private static RemoteAction action(Context context, int key, String name) {
        final String application = context.getPackageName();
        final int picture = context.getResources().getIdentifier(name, "drawable", application);
        final CharSequence words =
                context.getText(context.getResources().getIdentifier(name, "string", application));
        final PendingIntent press = PendingIntent.getBroadcast(
                context,
                key,
                new Intent(context, Press.class).putExtra(Intent.EXTRA_KEY_EVENT, key),
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        return new RemoteAction(Icon.createWithResource(context, picture), words, words, press);
    }

    /** Hears the buttons of the window. */
    public static final class Press extends BroadcastReceiver {
        @Override
        public void onReceive(Context context, Intent intent) {
            HearthActivity.press(intent.getIntExtra(Intent.EXTRA_KEY_EVENT, 0));
        }
    }

    /** Whether the application is in its small window: see {@code kit-ui/src/picture_in_picture.rs}. */
    static native void changed(boolean isShown);
}
