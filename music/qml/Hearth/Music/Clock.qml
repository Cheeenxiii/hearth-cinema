pragma Singleton

import QtQml

QtObject {
    // Seconds, as `3:07` or `1:02:45`.
    function time(seconds: real): string {
        const whole = Math.floor(seconds);
        const two = number => String(number).padStart(2, "0");
        const hours = Math.floor(whole / 3600);
        const minutes = Math.floor(whole / 60) % 60;
        if (hours > 0)
            return `${hours}:${two(minutes)}:${two(whole % 60)}`;
        return `${minutes}:${two(whole % 60)}`;
    }
}
