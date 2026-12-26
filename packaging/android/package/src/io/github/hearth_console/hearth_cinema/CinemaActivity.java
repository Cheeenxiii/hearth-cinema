package io.github.hearth_console.hearth_cinema;

import android.content.res.Configuration;

import io.github.hearth_console.kit.HearthActivity;

/** The launchers know the application by this name. */
public final class CinemaActivity extends HearthActivity {
    @Override
    protected void onUserLeaveHint() {
        super.onUserLeaveHint();
        PictureInPicture.leave(this);
    }

    @Override
    public void onPictureInPictureModeChanged(boolean isShown, Configuration configuration) {
        super.onPictureInPictureModeChanged(isShown, configuration);
        PictureInPicture.changed(this, isShown);
    }
}
