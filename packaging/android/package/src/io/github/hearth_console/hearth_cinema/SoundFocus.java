package io.github.hearth_console.hearth_cinema;

import android.content.Context;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.view.KeyEvent;

import io.github.hearth_console.kit.HearthActivity;

/**
 * The speakers, which one application has at a time: a film waits as another one
 * starts to play, or as a call comes.
 */
final class SoundFocus {
    private static AudioFocusRequest held;

    private SoundFocus() {}

    static void keep(Context context, boolean isPlaying) {
        final AudioManager audio = context.getSystemService(AudioManager.class);
        if (!isPlaying) {
            if (held != null) {
                audio.abandonAudioFocusRequest(held);
                held = null;
            }
            return;
        }
        if (held != null) {
            return;
        }
        final AudioFocusRequest request = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                .setAudioAttributes(new AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_MOVIE)
                        .build())
                .setOnAudioFocusChangeListener(change -> {
                    // A short sound over the film only lowers it, as the system does.
                    if (change == AudioManager.AUDIOFOCUS_LOSS
                            || change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) {
                        HearthActivity.press(KeyEvent.KEYCODE_MEDIA_PAUSE);
                    }
                })
                .build();
        if (audio.requestAudioFocus(request) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
            held = request;
        } else {
            HearthActivity.press(KeyEvent.KEYCODE_MEDIA_PAUSE);
        }
    }
}
