package moo.agent;

import java.lang.instrument.Instrumentation;
import moo.MooNative;

/** Startup entry point. Failures disable MooClient without stopping the game. */
public final class MooAgent {
    private MooAgent() {
    }

    public static void premain(String args, Instrumentation instrumentation) {
        try {
            long context = MooNative.create();
            if (context == 0) {
                System.err.println("[MooClient] native runtime unavailable");
                return;
            }
            MooNative.destroy(context);
        } catch (LinkageError | RuntimeException unavailable) {
            System.err.println("[MooClient] native runtime unavailable");
            return;
        }
        try {
            GameBridge.start(instrumentation);
        } catch (LinkageError | RuntimeException unavailable) {
            System.err.println("[MooClient] game bridge unavailable");
        }
    }
}
