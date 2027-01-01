package moo.agent;

import moo.MooNative;
import java.lang.management.ManagementFactory;

/** Standalone test JVM. The bundled JNI runtime publishes under this process's PID. */
public final class HudIpcFixture {
    public static void main(String[] args) throws Exception {
        VisibleHudTest.Game game = new VisibleHudTest.Game();
        VisibleHudTest.Player target = new VisibleHudTest.Player();
        target.name = "Sample";
        target.hp = 14;
        target.max = 20;
        game.theWorld.loadedEntityList.add(target);
        LocalModules modules = new LocalModules(VisibleHudTest.Game.class,
                VisibleHudTest.Local.class, VisibleHudTest.Settings.class);
        int mask = VisibleHud.PING_FIX | VisibleHud.NAME_TAGS | VisibleHud.PLAYER_ESP;
        long context = MooNative.create();
        if (context == 0) throw new AssertionError("Missing native context");
        try {
            // Take permissions from the real desktop writer in the isolated test directory.
            long pid = Long.parseLong(ManagementFactory.getRuntimeMXBean().getName().split("@")[0]);
            AgentSettings.Watcher watcher = AgentSettings.Watcher.local();
            boolean seen = false, stopped = false;
            for (int i = 0; i < 200; i++) {
                AgentSettings cfg = watcher.refresh(i * 50L, pid);
                if (cfg.modules != 0 && cfg.modules != mask) throw new AssertionError("invalid HUD mask");
                modules.tick(context, i * 50L, game, game.theWorld, game.local, game.gameSettings,
                        null, null, cfg.modules, true, false, false, false, 1000, 100, 0, false);
                if (seen && cfg.modules == 0) {
                    stopped = true;
                    break;
                }
                seen |= cfg.modules == mask;
                Thread.sleep(50);
            }
            if (!seen || !stopped) throw new AssertionError("HUD session did not open and close");
        } finally {
            modules.release(context);
            MooNative.destroy(context);
        }
    }
}
