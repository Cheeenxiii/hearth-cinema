/* What Rust asks of FBInk, whose settings are structures of C. */

#include <errno.h>
#include <string.h>

#include "fbink.h"

struct hearth_screen {
	uint32_t width;
	uint32_t height;
	uint32_t stride;
	uint32_t depth;
	bool     is_inverted;
};

static FBInkConfig quiet(void)
{
	FBInkConfig config;
	memset(&config, 0, sizeof(config));
	config.is_quiet = true;
	return config;
}

int hearth_screen_start(int fd, struct hearth_screen* screen)
{
	const FBInkConfig config = quiet();
	const int         result = fbink_init(fd, &config);
	if (result < 0) {
		return result;
	}
	FBInkState state;
	memset(&state, 0, sizeof(state));
	fbink_get_state(&config, &state);
	screen->width       = state.screen_width;
	screen->height      = state.screen_height;
	screen->stride      = state.scanline_stride;
	screen->depth       = state.bpp;
	screen->is_inverted = state.inverted_grayscale;
	return 0;
}

/* The numbers are those of `Refresh`, in Rust. */
int hearth_screen_refresh(int fd, uint32_t left, uint32_t top, uint32_t width, uint32_t height, int refresh)
{
	static const WFM_MODE_INDEX_T modes[] = { WFM_GL16, WFM_REAGL, WFM_GC16 };
	if (refresh < 0 || refresh >= (int) (sizeof(modes) / sizeof(modes[0]))) {
		return -(EINVAL);
	}
	FBInkConfig config = quiet();
	config.wfm_mode    = modes[refresh];
	/* This one only works on whole updates, and does not flash. */
	config.is_flashing = modes[refresh] == WFM_REAGL || modes[refresh] == WFM_GC16;
	return fbink_refresh(fd, top, left, width, height, &config);
}
