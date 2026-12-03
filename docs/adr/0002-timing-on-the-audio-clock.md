# Click timing counted in audio samples

Clicks are scheduled by the core `Sequencer`, called from the audio callback, which places each click on a fractional sample position. We rejected UI or OS timers, which drift and jitter by milliseconds; the sample clock of the output device is the only clock the listener hears. Consequence: the UI does not know exactly when a click sounds, so the beat indicator is approximate (one audio buffer, a few milliseconds).
