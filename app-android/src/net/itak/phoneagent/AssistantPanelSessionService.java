package net.itak.phoneagent;

import android.os.Bundle;
import android.service.voice.VoiceInteractionSession;
import android.service.voice.VoiceInteractionSessionService;

/**
 * Hands Android one floating panel per assistant
 * call (parity KG29), mirroring the original's
 * session service shape.
 */
public class AssistantPanelSessionService extends VoiceInteractionSessionService {

    @Override
    public VoiceInteractionSession onNewSession(Bundle args) {
        return new AssistantPanelSession(this);
    }
}
