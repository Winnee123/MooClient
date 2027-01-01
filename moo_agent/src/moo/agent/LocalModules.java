package moo.agent;

import moo.MooNative;
import java.nio.charset.StandardCharsets;

/** Optional bindings are resolved independently from the basic game bridge. */
final class LocalModules {
    static final int TIMER = 1 << 31;
    private final LocalTimer timer;
    private int timerPercent = 100;
    final TargetRules rules;
    private final VisualSettings visuals;
    private final EdgeWalk edge;
    private final Quickbar bar;
    private final InventoryWalk walk;
    private final InventoryTools inventory;
    private final LocalChest chest;
    private final LocalDelays delays;
    private final LocalConsumables consumables;
    private final VisibleHud hud;
    private final HudWriter writer;
    private boolean hudReady = true, showingFrame;
    private String notice = "";
    private long until;
    private Object level;
    private boolean privateWorld;

    interface HudWriter {
        int publish(long context, byte[] frame);
    }

    LocalModules(Class<?> game, Class<?> player, Class<?> options) {
        this(game, player, options, MooNative::publishHud);
    }

    LocalModules(Class<?> game, Class<?> player, Class<?> options, HudWriter writer) {
        this.writer = writer;
        rules = new TargetRules(game, player, options);
        visuals = new VisualSettings(game, player, options);
        edge = new EdgeWalk(game, player, options);
        bar = new Quickbar(game, player);
        walk = new InventoryWalk(game, player, options);
        inventory = new InventoryTools(game, player);
        chest = new LocalChest(game, player);
        consumables = new LocalConsumables(game, player, options);
        delays = new LocalDelays(game, player);
        timer = new LocalTimer(game);
        hud = new VisibleHud(game, player, rules);
    }

    int supported() {
        return visuals.supported() | edge.supported() | bar.supported() | walk.supported()
                | inventory.supported() | chest.supported() | consumables.supported() | rules.supported() | delays.supported()
                | (hudReady ? hud.supported() : 0) | (timer.supported() ? TIMER : 0);
    }

    int available() {
        return privateWorld ? supported() : supported() & ~(InventoryTools.REFILL | InventoryTools.INV_MANAGER
                | LocalChest.CHEST_STEALER | LocalConsumables.AUTO_SOUP | LocalConsumables.AUTO_POT | TIMER);
    }

    void configure(ModuleOptions opts) {
        edge.configure(opts);
        bar.configure(opts);
        walk.configure(opts);
        inventory.configure(opts);
        chest.configure(opts);
        consumables.configure(opts);
        rules.configure(opts);
    }

    void configureTiming(AgentSettings config) {
        delays.configure(config.delays);
        timerPercent = config.timerPercent;
    }

    boolean hasScene(int active) {
        return hudReady && (active & hud.supported() & ~VisibleHud.PING_FIX) != 0;
    }

    void tick(long context, long now, Object game, Object world, Object player, Object options,
              Object screen, Object pointed, int permissions, boolean playing,
              boolean attacking, boolean mining, boolean using, int brightness, int reduction,
              int fadeMs, boolean ghostBow) {
        if (level != world) {
            release(context);
            level = world;
        }
        privateWorld = inventory.privateWorld(game);
        int allowed = permissions & available();
        int active = playing ? allowed : 0;
        timer.tick(game, world, privateWorld && (active & TIMER) != 0, timerPercent);
        int inMenu = screen == null ? 0 : allowed;
        rules.tick(world, player, playing ? options : null, pointed, active);
        boolean protectedTarget = pointed != null && !rules.eligible(player, pointed);
        int selection = protectedTarget ? active & ~Quickbar.AUTO_WEAPON : active;
        consumables.tick(game, player, options, active, now);
        bar.tick(game, player, using ? 0 : selection, attacking, mining, pointed != null);
        walk.tick(game, player, options, screen, active | inMenu);
        edge.tick(game, player, options, active);
        inventory.tick(game, player, screen, inMenu, now);
        chest.tick(game, player, screen, active | inMenu, now);
        visuals.tick(game, player, options, active, brightness, reduction, fadeMs);
        delays.tick(game, player, active, attacking, mining, using);

        String update = rules.pollNotice();
        if (!update.isEmpty()) {
            notice = update;
            until = now + 1200;
        }
        renderHud(context, now, game, world, player, active, ghostBow);
    }

    // Additional visual samples must never tick movement or inventory controls.
    void renderHud(long context, long now, Object game, Object world, Object player,
                   int active, boolean ghostBow) {
        if (level != world || world == null || player == null) {
            publish(context, "");
            return;
        }
        if ((active & TargetRules.FRIENDS) == 0 || now >= until) notice = "";
        if (!hudReady) return;
        String rows = hud.frame(game, player, active, ghostBow);
        if (!notice.isEmpty()) rows = "notice,0,0,0,0," + notice + "\n" + rows;
        if ((active & hud.supported()) != 0) rows = "status,0,0,0,0," + hud.status() + "\n" + rows;
        publish(context, rows);
    }

    static byte[] packet(long time, String rows) {
        String payload = time + "\n" + rows;
        // Only complete ASCII records may cross the JNI page boundary.
        if (payload.length() > 16384) payload = payload.substring(0, payload.lastIndexOf('\n', 16383) + 1);
        return payload.getBytes(StandardCharsets.US_ASCII);
    }

    private void publish(long context, String rows) {
        if (!hudReady || (!showingFrame && rows.isEmpty())) return;
        try {
            byte[] frame = packet(System.currentTimeMillis(), rows);
            if (writer.publish(context, frame) == 0) showingFrame = !rows.isEmpty();
        } catch (RuntimeException transientFailure) {
            // A transient failure must not permanently withdraw every HUD module.
        } catch (LinkageError unavailable) {
            hudReady = showingFrame = false;
        }
    }

    void restoreVisuals() {
        timer.release();
        visuals.release();
    }

    void release(long context) {
        pause(context, null, null);
    }

    void pause(long context, Object game, Object world) {
        timer.release();
        if (world == null || world != level) {
            level = null;
            privateWorld = false;
            rules.release();
        } else {
            // Revoke the old inputs without losing the current world's friend
            // list or advertising permissions carried over from another world.
            rules.tick(world, null, null, null, 0);
            privateWorld = inventory.privateWorld(game);
        }
        notice = "";
        consumables.release();
        visuals.release();
        edge.release();
        bar.release();
        walk.release();
        inventory.release();
        chest.release();
        publish(context, "");
    }
}
