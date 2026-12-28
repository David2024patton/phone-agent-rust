package net.itak.phoneagent;

import android.service.voice.VoiceInteractionService;

/**
 * The digital assistant service (parity KG29).
 * Bound by Android only while Alpha83 is the chosen
 * digital assistant app; the system picks it, never
 * the app. Hands each assistant call to
 * AssistantPanelSessionService, which shows the
 * floating panel.
 */
public class AssistantPanelService extends VoiceInteractionService {
}
