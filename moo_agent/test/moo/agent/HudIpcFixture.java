package moo.agent;

import moo.MooNative;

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
            // Keep the mapping alive through several reader retries, even on a busy machine.
            for (int i = 0; i < 20; i++) {
                modules.tick(context, i * 50L, game, game.theWorld, game.local, game.gameSettings,
                        null, null, mask, true, false, false, false, 1000, 100, 0, false);
                Thread.sleep(50);
            }
        } finally {
            modules.release(context);
            MooNative.destroy(context);
        }
    }
}
