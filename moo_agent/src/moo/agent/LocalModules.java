package moo.agent;

import moo.MooNative;
import java.nio.charset.StandardCharsets;

/** Optional bindings are resolved independently from the basic game bridge. */
final class LocalModules {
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
    private boolean hudReady = true, showingFrame;
    private String notice = "";
    private long until;
    private Object level;
    private boolean privateWorld;

    LocalModules(Class<?> game, Class<?> player, Class<?> options) {
        rules = new TargetRules(game, player, options);
        visuals = new VisualSettings(game, player, options);
        edge = new EdgeWalk(game, player, options);
        bar = new Quickbar(game, player);
        walk = new InventoryWalk(game, player, options);
        inventory = new InventoryTools(game, player);
        chest = new LocalChest(game, player);
        consumables = new LocalConsumables(game, player, options);
        delays = new LocalDelays(game, player);
        hud = new VisibleHud(game, player);
    }

    int supported() {
        return visuals.supported() | edge.supported() | bar.supported() | walk.supported()
                | inventory.supported() | chest.supported() | consumables.supported() | rules.supported() | delays.supported()
                | (hudReady ? hud.supported() : 0);
    }

    int available() {
        return privateWorld ? supported() : supported() & ~(InventoryTools.REFILL | InventoryTools.INV_MANAGER
                | LocalChest.CHEST_STEALER | LocalConsumables.AUTO_SOUP | LocalConsumables.AUTO_POT);
    }

    void tick(long context, long now, Object game, Object world, Object player, Object options,
              Object screen, Object pointed, int permissions, boolean playing,
              boolean attacking, boolean mining, boolean using) {
        if (level != world) {
            release(context);
            level = world;
        }
        privateWorld = inventory.privateWorld(game);
        int allowed = permissions & available();
        int active = playing ? allowed : 0;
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
        visuals.tick(game, player, options, active);
        delays.tick(game, player, active, attacking, mining, using);

        String update = rules.pollNotice();
        if (!update.isEmpty()) {
            notice = update;
            until = now + 1200;
        }
        if ((active & TargetRules.FRIENDS) == 0 || now >= until) notice = "";
        if (!hudReady) return;
        String rows = hud.frame(game, player, active);
        if (!notice.isEmpty()) rows = "notice,0,0,0,0," + notice + "\n" + rows;
        publish(context, rows);
    }

    private void publish(long context, String rows) {
        if (!showingFrame && rows.isEmpty()) return;
        try {
            byte[] frame = (System.currentTimeMillis() + "\n" + rows).getBytes(StandardCharsets.US_ASCII);
            hudReady = MooNative.publishHud(context, frame) == 0;
            showingFrame = hudReady && !rows.isEmpty();
        } catch (RuntimeException | LinkageError unavailable) {
            hudReady = showingFrame = false;
        }
    }

    void release(long context) {
        level = null;
        privateWorld = false;
        notice = "";
        consumables.release();
        visuals.release();
        edge.release();
        bar.release();
        walk.release();
        inventory.release();
        chest.release();
        rules.release();
        publish(context, "");
    }
}
