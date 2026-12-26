package io.github.hearth_console.hearth_cinema;

import android.app.Activity;
import android.app.AppOpsManager;
import android.app.PendingIntent;
import android.app.PictureInPictureParams;
import android.app.RemoteAction;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.drawable.Icon;
import android.os.Build;
import android.os.Process;
import android.util.Rational;
import android.view.KeyEvent;

import java.util.Collections;
import java.util.List;
import java.util.Objects;

import io.github.hearth_console.kit.HearthActivity;
import io.github.hearth_console.kit.Stage;

/**
 * The small window over the other applications, where a film goes on once the
 * viewer leaves the application.
 */
public final class PictureInPicture {
    /** What there is to show: the numbers are those of {@code PlayerView.qml}. */
    private static final int NOTHING = 0;

    private static final int PLAYING = 1;

    /** The shapes that Android takes, the width over the height. */
    private static final double NARROWEST = 0.42;

    private static final double WIDEST = 2.38;

    private static int film = NOTHING;
    private static boolean hasPicture;
    private static Rational shape;
    private static String playWords;
    private static String pauseWords;

    private PictureInPicture() {}

    /** For {@code cpp/picture_in_picture_android.cpp}, on the thread of the activity. */
    static void offer(
            Activity activity, int offered, boolean isShown, double ratio, String play, String pause) {
        final Rational shaped =
                new Rational((int) Math.round(Math.max(NARROWEST, Math.min(WIDEST, ratio)) * 1000), 1000);
        if (offered == film && isShown == hasPicture && shaped.equals(shape) && Objects.equals(play, playWords)) {
            return;
        }
        film = offered;
        hasPicture = isShown;
        shape = shaped;
        tellPossible(hasSmallWindow(activity));
        playWords = play;
        pauseWords = pause;
        // A film that is still loading would not hear that it has to wait.
        SoundFocus.keep(activity, film == PLAYING && hasPicture);
        if (!hasSmallWindow(activity)) {
            return;
        }
        activity.setPictureInPictureParams(wishes(activity));
        if (activity.isInPictureInPictureMode()) {
            leaveWithoutFilm(activity);
        }
    }

    /** The viewer presses the button of the player. */
    static void enter(Activity activity) {
        if (film != NOTHING && hasSmallWindow(activity)) {
            activity.enterPictureInPictureMode(wishes(activity));
        }
    }

    /** The viewer leaves the application: newer systems open the window by themselves. */
    static void leave(Activity activity) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S && film == PLAYING && hasSmallWindow(activity)) {
            activity.enterPictureInPictureMode(wishes(activity));
        }
    }

    /** The viewer may also have refused it to the application, in the settings of the system. */
    private static boolean hasSmallWindow(Context context) {
        return Stage.isHandheld(context)
                && context.getPackageManager().hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE)
                && context.getSystemService(AppOpsManager.class)
                                .checkOpNoThrow(
                                        AppOpsManager.OPSTR_PICTURE_IN_PICTURE,
                                        Process.myUid(),
                                        context.getPackageName())
                        == AppOpsManager.MODE_ALLOWED;
    }

    static void changed(Activity activity, boolean isShown) {
        // The film may have ended as the window opened.
        if (isShown) {
            leaveWithoutFilm(activity);
        }
        tellShown(isShown);
    }

    /** Nothing but a film fits in the small window. */
    private static void leaveWithoutFilm(Activity activity) {
        if (film == NOTHING) {
            activity.moveTaskToBack(true);
        }
    }

    private static PictureInPictureParams wishes(Context context) {
        final List<RemoteAction> actions;
        if (film == NOTHING) {
            actions = Collections.emptyList();
        } else if (film == PLAYING) {
            actions = Collections.singletonList(action(
                    context, KeyEvent.KEYCODE_MEDIA_PAUSE, R.drawable.picture_in_picture_pause, pauseWords));
        } else {
            actions = Collections.singletonList(action(
                    context, KeyEvent.KEYCODE_MEDIA_PLAY, R.drawable.picture_in_picture_play, playWords));
        }
        final PictureInPictureParams.Builder wishes =
                new PictureInPictureParams.Builder().setAspectRatio(shape).setActions(actions);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            wishes.setAutoEnterEnabled(film == PLAYING);
        }
        return wishes.build();
    }

    /** A button of the window, which presses this key. */
    private static RemoteAction action(Context context, int key, int picture, String words) {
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

    /** Whether the application is in its small window: see {@code src/bridge/picture_in_picture.rs}. */
    private static native void tellShown(boolean isShown);

    /** Whether the system has a small window: see {@code src/bridge/picture_in_picture.rs}. */
    private static native void tellPossible(boolean isPossible);
}
