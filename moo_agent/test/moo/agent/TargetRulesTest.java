package moo.agent;

import java.util.UUID;

public final class TargetRulesTest {
    public static class Item {}
    public static class Sword extends Item {}
    public static class Axe extends Item {}
    public static class Stack {
        public int stackSize = 1;
        Item item;
        public Item getItem() { return item; }
    }
    public static class Living {
        public int ticksExisted = 20;
        UUID id = UUID.randomUUID();
        String team;
        public UUID getUniqueID() { return id; }
        public boolean isOnSameTeam(Living other) {
            return team != null && team.equalsIgnoreCase(other.team);
        }
    }
    public static class Player extends Living {
        public Object getTeam() { return team; }
        Stack stack;
        public Stack getHeldItem() { return stack; }
    }
    public static class Local extends Player {}
    public static class Remote extends Player {}
    public static class Key {
        boolean down, unavailable;
        public boolean isKeyDown() {
            if (unavailable) throw new IllegalStateException("changing key");
            return down;
        }
    }
    public static class Settings {
        public Key keyBindPickBlock = new Key();
    }

    private final Object world = new Object();
    private final Local local = new Local();
    private final Remote target = new Remote();
    private final Settings options = new Settings();
    private final TargetRules rules = new TargetRules(Local.class, Settings.class, Sword.class, Axe.class);

    public static void main(String[] args) {
        new TargetRulesTest().support();
        new TargetRulesTest().teamsAndAge();
        new TargetRulesTest().friends();
        new TargetRulesTest().inputRecovery();
        new TargetRulesTest().session();
        new TargetRulesTest().frameDelay();
        new TargetRulesTest().weapons();
        new TargetRulesTest().preferences();
        System.out.println("TargetRulesTest OK");
    }

    private void inputRecovery() {
        pick(target, false);
        pick(target, true);
        rules.tick(world, local, null, null, 0);
        check(rules.pollNotice().isEmpty(), "old notice survived deactivation");
        pick(target, false);
        options.keyBindPickBlock.unavailable = true;
        pick(target, true);
        options.keyBindPickBlock.unavailable = false;
        pick(target, true);
        check((rules.supported() & TargetRules.FRIENDS) != 0 && !rules.eligible(local, target),
                "a failed sample must not drop friend protection");
        pick(target, false);
        pick(target, true);
        check(rules.eligible(local, target) && "Friend removed".equals(rules.pollNotice()),
                "fresh press after a failed sample");
    }

    private void preferences() {
        java.util.Map<String, String> values = new java.util.HashMap<>();
        values.put("visual_teams_require_team", "1");
        values.put("visual_anti_bot_min_ticks", "80");
        values.put("visual_weapons_sword", "0");
        values.put("visual_friends_notify", "0");
        rules.configure(ModuleOptions.parse(values));
        rules.tick(world, local, options, null, TargetRules.TEAM);
        check(!rules.eligible(local, target), "teams required for both");
        local.team = "blue";
        check(!rules.eligible(local, target), "target needs a team");
        target.team = "red";
        local.team = null;
        check(!rules.eligible(local, target), "local player needs a team");
        local.team = "blue";
        check(rules.eligible(local, target), "distinct teams");
        target.team = "BLUE";
        check(!rules.eligible(local, target), "original team protection still applies");
        rules.tick(world, local, options, null, TargetRules.ANTI_BOT);
        target.ticksExisted = 79;
        check(!rules.eligible(local, target) && rules.hudFlags(target) == 1, "custom minimum age");
        target.ticksExisted = 80;
        check(rules.eligible(local, target) && rules.hudFlags(target) == 0, "exact age threshold");
        pick(target, false);
        pick(target, true);
        check(!rules.eligible(local, target) && rules.pollNotice().isEmpty(), "silent addition");
        values.put("visual_friends_lock", "1");
        rules.configure(ModuleOptions.parse(values));
        pick(target, false);
        pick(target, true);
        check(rules.hudFlags(target) == 2 && !rules.eligible(local, target), "locked list remains active");
        values.put("visual_friends_lock", "0");
        rules.configure(ModuleOptions.parse(values));
        pick(target, true);
        check(rules.hudFlags(target) == 2, "unlock must not consume a held key");
        pick(target, false);
        pick(target, true);
        check(rules.hudFlags(target) == 0 && rules.pollNotice().isEmpty(), "silent removal");
        rules.tick(world, local, options, null, TargetRules.WEAPONS);
        local.stack = new Stack();
        local.stack.item = new Sword();
        check(!rules.weaponAllowed(local), "sword filter");
        local.stack.item = new Axe();
        check(rules.weaponAllowed(local), "axe independent of sword");
        values.put("visual_weapons_axe", "0");
        rules.configure(ModuleOptions.parse(values));
        check(!rules.weaponAllowed(local), "both disabled");
        local.stack.item = new Sword();
        check(!rules.weaponAllowed(local), "no permissive fallback");
        values.put("visual_weapons_sword", "1");
        rules.configure(ModuleOptions.parse(values));
        check(rules.weaponAllowed(local), "sword independent of axe");
        local.stack.item = new Axe();
        check(!rules.weaponAllowed(local), "axe filter");
    }

    private void frameDelay() {
        LocalModules modules = new LocalModules(Object.class, Local.class, Settings.class,
                (ctx, bytes) -> 0);
        Object game = new Object();
        for (boolean down : new boolean[]{false, true}) {
            options.keyBindPickBlock.down = down;
            modules.tick(1, 0, game, world, local, options, null, target, TargetRules.FRIENDS,
                    true, false, false, false, 1000, 100, 0, false);
        }
        check(modules.rules.hudFlags(target) == 2, "friend selected");
        modules.pause(1, game, world);
        check(modules.rules.hudFlags(target) == -1, "old input revoked");
        modules.rules.tick(world, local, options, target, TargetRules.FRIENDS);
        check(modules.rules.hudFlags(target) == 2, "delayed frame must preserve world list");
        modules.pause(1, game, null);
        modules.rules.tick(world, local, options, target, TargetRules.FRIENDS);
        check(modules.rules.hudFlags(target) == 0, "departing from world must clear friends");
    }

    private void support() {
        check(rules.supported() == 1920, "all four filters");
        TargetRules missing = new TargetRules(Object.class, Object.class, Object.class);
        check(missing.supported() == 0, "unknown mappings");
        TargetRules partial = new TargetRules(Local.class, Object.class, Sword.class, String.class);
        check(partial.supported() == (128 | 512), "unavailable weapon or key is isolated");
    }

    private void teamsAndAge() {
        rules.tick(world, local, options, null, 128);
        check(rules.eligible(local, target), "both unteamed");
        check(!rules.eligible(local, local) && !rules.eligible(local, null), "self and null");
        check(!rules.eligible(local, new Living()), "nonplayer");
        local.team = "Blue";
        target.team = "blue";
        check(!rules.eligible(local, target), "native team comparison");
        target.team = "red";
        check(rules.eligible(local, target), "different team");
        rules.tick(world, local, options, null, 512);
        target.team = "Blue";
        target.ticksExisted = 19;
        check(!rules.eligible(local, target), "newly spawned");
        check(rules.hudFlags(target) == 1, "age flag");
        target.ticksExisted = 20;
        check(rules.eligible(local, target), "age boundary with team filter off");
        check(rules.hudFlags(target) == 0, "not a bot");
        target.id = null;
        check(!rules.eligible(local, target), "missing UUID");
        target.id = new UUID(0, 0);
        check(!rules.eligible(local, target), "empty UUID");
        check(rules.hudFlags(target) == 1, "invalid UUID flag");
        rules.tick(world, local, options, null, 0);
        check(rules.eligible(local, target), "disabled");
        check(rules.hudFlags(target) < 0, "no metadata when disabled");
    }

    private void pick(Object player, boolean down) {
        options.keyBindPickBlock.down = down;
        rules.tick(world, local, options, player, 256);
    }

    private void friends() {
        pick(target, true);
        check(rules.pollNotice().isEmpty(), "already held at activation");
        pick(target, false);
        pick(null, true);
        pick(target, true);
        check(rules.eligible(local, target), "dragging onto a player");
        for (Object invalid : new Object[]{new Living(), local, new Object()}) {
            pick(null, false);
            pick(invalid, true);
            check(rules.pollNotice().isEmpty(), "invalid target");
        }
        pick(target, false);
        options.keyBindPickBlock = new Key();
        pick(target, true);
        pick(target, true);
        check(!rules.eligible(local, target), "held press toggles just once");
        check(rules.hudFlags(target) == 2, "friend flag");
        target.ticksExisted = 1;
        rules.tick(world, local, options, target, TargetRules.FRIENDS | TargetRules.ANTI_BOT);
        check(rules.hudFlags(target) == 3, "combined flags");
        target.ticksExisted = 20;
        check("Friend added".equals(rules.pollNotice()) && rules.pollNotice().isEmpty(), "single notice");
        Remote replacement = new Remote();
        check(rules.eligible(local, replacement), "another player");
        replacement.id = target.id;
        check(!rules.eligible(local, replacement), "same UUID on replacement entity");
        rules.tick(world, local, null, null, 0);
        pick(replacement, true);
        check(!rules.eligible(local, target), "pause preserves friends without retriggering");
        pick(replacement, false);
        pick(replacement, true);
        check(rules.eligible(local, target), "fresh press removes friend");
        check("Friend removed".equals(rules.pollNotice()), "removal notice");
    }

    private void session() {
        pick(target, false);
        pick(target, true);
        rules.tick(new Object(), local, options, target, 256);
        check(rules.eligible(local, target) && rules.pollNotice().isEmpty(), "world change");
        pick(target, false);
        pick(target, true);
        rules.tick(null, null, null, null, 0);
        pick(target, true);
        check(rules.eligible(local, target) && rules.pollNotice().isEmpty(), "disconnect");
        pick(target, false);
        pick(target, true);
        rules.release();
        pick(target, true);
        check(rules.eligible(local, target) && rules.pollNotice().isEmpty(), "explicit release");
    }

    private void weapons() {
        rules.tick(world, local, options, null, 1024);
        check(!rules.weaponAllowed(local), "empty hand");
        local.stack = new Stack();
        check(!rules.weaponAllowed(local), "missing item");
        local.stack.item = new Sword();
        check(rules.weaponAllowed(local), "sword");
        local.stack.item = new Axe();
        check(rules.weaponAllowed(local), "axe");
        local.stack.stackSize = 0;
        check(!rules.weaponAllowed(local), "empty stack");
        local.stack.stackSize = 1;
        local.stack.item = new Item();
        check(!rules.weaponAllowed(local), "other item");
        rules.tick(world, local, options, null, 0);
        check(rules.weaponAllowed(local), "filter off");
    }

    private static void check(boolean result, String message) {
        if (!result) throw new AssertionError(message);
    }
}
