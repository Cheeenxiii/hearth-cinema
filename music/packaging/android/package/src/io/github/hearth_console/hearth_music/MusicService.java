package io.github.hearth_console.hearth_music;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.drawable.Icon;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.util.Log;

import java.util.concurrent.TimeUnit;

/**
 * Lets the music go on while the application is not seen: Android shows the song
 * on the locked screen, with its buttons, and those of the headphones act on it.
 * What plays belongs to the application, which this asks, and which tells it.
 * The service ends once the music has been paused or over for long; the keys of the
 * headphones then still act on the song.
 */
public final class MusicService extends Service {
    private static final String TAG = "HearthMusic";
    private static final String CHANNEL = "playing";
    private static final int NOTIFICATION = 1;

    /** What is asked of the application: see {@code music/src/bridge/session.rs}. */
    private static final int PLAY = 0;
    private static final int PAUSE = 1;
    private static final int NEXT = 2;
    private static final int PREVIOUS = 3;
    private static final int SEEK = 4;

    /** In the intents of the buttons. */
    private static final String ASKED = "asked";

    /** The side of the smallest cover that is shown whole, in pixels. */
    private static final int COVER = 640;

    /** Music that is paused for so long is not listened to any more. */
    private static final long LONGEST_PAUSE = TimeUnit.MINUTES.toMillis(10);

    private static final Handler MAIN = new Handler(Looper.getMainLooper());

    // All that follows belongs to the thread of the interface of Android.

    /** What plays; null for nothing. */
    private static Song song;
    /** Its cover; null until it is known. */
    private static Bitmap cover;
    /** Has the keys of the headphones and of a remote; null for no song. */
    private static MediaSession session;
    /** The one that shows the song; null for none. */
    private static MusicService shown;
    /** Android was asked for one, which is still to come. */
    private static boolean isStarting;

    private final Runnable stop = this::stop;
    private AudioManager audio;
    private AudioFocusRequest focus;
    private boolean hasFocus;
    /** Another application only needs the sound for a while: the music then goes on. */
    private boolean isInterrupted;
    /** The application was asked to pause, and has not done so yet. */
    private boolean awaitsPause;
    private PowerManager.WakeLock awake;

    /** The headphones were unplugged. */
    private final BroadcastReceiver unplugged = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            pause(false);
        }
    };

    /** The song, and what can be done with it. The times are in milliseconds. */
    private static final class Song {
        final long number;
        final String title;
        final String artist;
        final String album;
        final long length;
        final long position;
        final boolean isPlaying;
        final boolean canSkip;

        Song(long number, String title, String artist, String album, long length, long position,
                boolean isPlaying, boolean canSkip) {
            this.number = number;
            this.title = title;
            this.artist = artist;
            this.album = album;
            this.length = length;
            this.position = position;
            this.isPlaying = isPlaying;
            this.canSkip = canSkip;
        }
    }

    // For `music/cpp/session_android.cpp`, from any thread. The times are in seconds.

    static void show(Context context, long number, String title, String artist, String album,
            double length, double position, boolean isPlaying, boolean canSkip) {
        final Song told = new Song(number, title, artist, album, (long) (length * 1000), (long) (position * 1000),
                isPlaying, canSkip);
        MAIN.post(() -> {
            if (song == null || song.number != told.number) {
                cover = null;
            }
            song = told;
            if (session == null) {
                session = new MediaSession(context.getApplicationContext(), TAG);
                session.setCallback(new Buttons());
                session.setSessionActivity(application(context.getApplicationContext()));
            }
            if (shown != null) {
                shown.update();
                return;
            }
            describe();
            if (told.isPlaying && !isStarting) {
                start(context);
            }
        });
    }

    static void showCover(long number, byte[] file) {
        final BitmapFactory.Options options = new BitmapFactory.Options();
        options.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(file, 0, file.length, options);
        options.inSampleSize = Math.max(1, Math.min(options.outWidth, options.outHeight) / COVER);
        options.inJustDecodeBounds = false;
        final Bitmap picture = BitmapFactory.decodeByteArray(file, 0, file.length, options);
        MAIN.post(() -> {
            if (song != null && song.number == number) {
                cover = picture;
                if (shown != null) {
                    shown.update();
                } else {
                    describe();
                }
            }
        });
    }

    static void showNothing() {
        MAIN.post(() -> {
            song = null;
            cover = null;
            if (session != null) {
                session.release();
                session = null;
            }
            if (shown != null) {
                shown.stop();
            }
        });
    }

    /** Has the application act on what plays. The position is in seconds, for {@link #SEEK}. */
    private static native void ask(int command, double position);

    private static void start(Context context) {
        try {
            context.startForegroundService(new Intent(context, MusicService.class));
            isStarting = true;
        } catch (IllegalStateException error) {
            // The application is not seen any more: Android may stop the music.
            Log.w(TAG, "the music cannot go on without the application", error);
        }
    }

    @Override
    public void onCreate() {
        super.onCreate();
        audio = getSystemService(AudioManager.class);
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                .setAudioAttributes(new AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                        .build())
                .setOnAudioFocusChangeListener(this::takeFocus)
                .build();
        awake = getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "hearth:music");
        final NotificationChannel channel = new NotificationChannel(
                CHANNEL, getString(R.string.playing), NotificationManager.IMPORTANCE_LOW);
        channel.setShowBadge(false);
        getSystemService(NotificationManager.class).createNotificationChannel(channel);
        registerReceiver(unplugged, new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY));
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int start) {
        final int asked = intent.getIntExtra(ASKED, -1);
        if (asked >= 0) {
            press(asked);
            if (shown != this) {
                stopSelf(start);
            }
            return START_NOT_STICKY;
        }
        isStarting = false;
        // Android ends an application that does not, even with nothing to show.
        startForeground(NOTIFICATION, notification());
        shown = this;
        if (song == null) {
            stop();
        } else {
            update();
        }
        return START_NOT_STICKY;
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    /** The application ends as it leaves the list of those that were used. */
    @Override
    public void onTaskRemoved(Intent intent) {
        pause(false);
        stop();
    }

    @Override
    public void onDestroy() {
        if (shown == this) {
            shown = null;
        }
        MAIN.removeCallbacks(stop);
        unregisterReceiver(unplugged);
        audio.abandonAudioFocusRequest(focus);
        if (awake.isHeld()) {
            awake.release();
        }
        super.onDestroy();
    }

    private void stop() {
        shown = null;
        stopForeground(STOP_FOREGROUND_REMOVE);
        stopSelf();
    }

    private void update() {
        if (awaitsPause) {
            if (song.isPlaying) {
                return;
            }
            awaitsPause = false;
        }
        stopLater();
        if (song.isPlaying) {
            isInterrupted = false;
            hasFocus = hasFocus || audio.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED;
            if (!hasFocus) {
                // Someone is on the phone.
                pause(false);
                return;
            }
            if (!awake.isHeld()) {
                awake.acquire();
            }
        } else if (awake.isHeld()) {
            awake.release();
        }
        describe();
        getSystemService(NotificationManager.class).notify(NOTIFICATION, notification());
    }

    /** Tells the session what plays. */
    private static void describe() {
        session.setMetadata(new MediaMetadata.Builder()
                .putString(MediaMetadata.METADATA_KEY_TITLE, song.title)
                .putString(MediaMetadata.METADATA_KEY_ARTIST, song.artist)
                .putString(MediaMetadata.METADATA_KEY_ALBUM, song.album)
                .putLong(MediaMetadata.METADATA_KEY_DURATION, song.length)
                .putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, cover)
                .build());
        final long skipping = song.canSkip ? PlaybackState.ACTION_SKIP_TO_NEXT : 0;
        session.setPlaybackState(new PlaybackState.Builder()
                .setActions(PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE
                        | PlaybackState.ACTION_STOP | PlaybackState.ACTION_SEEK_TO
                        | PlaybackState.ACTION_SKIP_TO_PREVIOUS | skipping)
                .setState(song.isPlaying ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED,
                        song.position, song.isPlaying ? 1 : 0)
                .build());
        session.setActive(true);
    }

    private Notification notification() {
        final Notification.Builder builder = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(R.drawable.music_notes)
                .setContentIntent(application(this))
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                .setCategory(Notification.CATEGORY_TRANSPORT)
                .setShowWhen(false);
        if (song == null) {
            return builder.build();
        }
        final Notification.MediaStyle style = new Notification.MediaStyle().setMediaSession(session.getSessionToken());
        builder.setContentTitle(song.title)
                .setContentText(song.artist)
                .setSubText(song.album)
                .setLargeIcon(cover)
                .addAction(button(PREVIOUS, R.drawable.previous, R.string.previous));
        if (song.isPlaying) {
            builder.addAction(button(PAUSE, R.drawable.pause, R.string.pause));
        } else {
            builder.addAction(button(PLAY, R.drawable.play, R.string.play));
        }
        if (song.canSkip) {
            builder.addAction(button(NEXT, R.drawable.next, R.string.next));
            style.setShowActionsInCompactView(0, 1, 2);
        } else {
            style.setShowActionsInCompactView(0, 1);
        }
        return builder.setStyle(style).build();
    }

    private Notification.Action button(int asked, int icon, int name) {
        final Intent intent = new Intent(this, MusicService.class).putExtra(ASKED, asked);
        final PendingIntent press = PendingIntent.getService(this, asked, intent, PendingIntent.FLAG_IMMUTABLE);
        return new Notification.Action.Builder(Icon.createWithResource(this, icon), getString(name), press).build();
    }

    /** Shows the application again, as it was left. */
    private static PendingIntent application(Context context) {
        final Intent intent = context.getPackageManager().getLaunchIntentForPackage(context.getPackageName());
        return PendingIntent.getActivity(context, 0, intent, PendingIntent.FLAG_IMMUTABLE);
    }

    /** Whoever acts on the music does not wait for another application to be done. */
    private static void press(int asked) {
        if (shown != null) {
            if (asked == PAUSE) {
                shown.pause(false);
                return;
            }
            shown.isInterrupted = false;
        }
        ask(asked, 0);
    }

    /** The music goes on by itself after an interruption alone. */
    private void pause(boolean isInterruption) {
        isInterrupted = isInterruption;
        if (song != null && song.isPlaying && !awaitsPause) {
            awaitsPause = true;
            ask(PAUSE, 0);
        }
        stopLater();
    }

    /** Stops once the music has been paused for long. */
    private void stopLater() {
        MAIN.removeCallbacks(stop);
        if (song != null && !song.isPlaying && !isInterrupted) {
            MAIN.postDelayed(stop, LONGEST_PAUSE);
        }
    }

    private void takeFocus(int change) {
        if (change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK) {
            // Android lowers the music by itself.
            return;
        }
        hasFocus = change == AudioManager.AUDIOFOCUS_GAIN;
        if (!hasFocus) {
            final boolean wasPlaying = isInterrupted || (song != null && song.isPlaying && !awaitsPause);
            pause(wasPlaying && change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT);
        } else if (isInterrupted) {
            press(PLAY);
        }
    }

    /** Those of the locked screen, of the headphones and of a remote. */
    private static final class Buttons extends MediaSession.Callback {
        @Override
        public void onPlay() {
            press(PLAY);
        }

        @Override
        public void onPause() {
            press(PAUSE);
        }

        @Override
        public void onStop() {
            press(PAUSE);
        }

        @Override
        public void onSkipToNext() {
            press(NEXT);
        }

        @Override
        public void onSkipToPrevious() {
            press(PREVIOUS);
        }

        @Override
        public void onSeekTo(long position) {
            ask(SEEK, position / 1000.0);
        }
    }
}
