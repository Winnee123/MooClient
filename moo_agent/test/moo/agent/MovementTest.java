package moo.agent;

import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.util.HashMap;
import java.util.Map;

/** Deterministic tests against the synthetic classes compiled from FakeGameMain.java. */
public final class MovementTest {
    public static void main(String[] args) throws Exception {
        Class.forName("FakeGameMain", false, MovementTest.class.getClassLoader());
        Constructor<?> newPlayer = Class.forName("bew").getDeclaredConstructor(int.class);
        Constructor<?> newSettings = Class.forName("avh").getDeclaredConstructor();
        newPlayer.setAccessible(true);
        newSettings.setAccessible(true);
        Object player = newPlayer.newInstance(1);
        Object settings = newSettings.newInstance();
        Object input = get(player, "b");
        Object jumpKey = get(settings, "ac");
        Object sprintKey = get(settings, "ae");
        Movement control = new Movement(player.getClass(), settings.getClass());
        check(control.supportsSprint() && control.supportsNoJumpDelay(), "Missing movement controls");

        set(input, "b", 1f);
        set(player, "C", false);
        control.tick(player, settings, true, false);
        check(!running(player), "Started sprinting in midair");
        set(player, "C", true);
        set(player, "au", 10);
        control.tick(player, settings, true, false);
        check(!running(player), "Started sprinting while hurt");
        set(player, "au", 0);
        set(jumpKey, "h", true);
        set(player, "bn", 7);
        control.tick(player, settings, true, true);
        check(control.jumping(settings) && !running(player), "Started sprinting during a jump");
        check((Integer) get(player, "bn") == 0 && (Integer) get(player, "jumps") == 0,
                "Removing a cooldown generated a jump");

        set(jumpKey, "h", false);
        control.tick(player, settings, true, false);
        check(running(player), "Grounded forward movement did not start sprint");
        set(player, "C", false);
        control.tick(player, settings, true, false);
        check(running(player), "Natural takeoff cancelled an existing sprint");
        set(player, "sprinting", false); // Minecraft stopped the sprint during a hit.
        control.tick(player, settings, true, false);
        check(!running(player), "Restarted after a midair cancellation");
        set(player, "C", true);
        for (int i = 0; i < 10; i++) control.tick(player, settings, true, false);
        check(!running(player), "Overrode a cancellation with forward still held");
        set(input, "b", 0f);
        control.tick(player, settings, true, false);
        set(input, "b", 1f);
        control.tick(player, settings, true, false);
        check(running(player), "Fresh forward motion did not rearm Sprint");

        set(sprintKey, "h", true);
        control.tick(player, settings, true, false);
        set(sprintKey, "h", false);
        control.release();
        check(running(player), "Stopped a user-controlled sprint");
        control.tick(player, settings, true, false);
        control.tick(player, settings, false, false);
        check(running(player), "Claimed an existing sprint");
        set(player, "sprinting", false);
        control.tick(player, settings, true, false);
        control.release();
        check(!running(player), "Did not release a module-owned sprint");
        check(!(Boolean) get(sprintKey, "h") && !control.jumping(settings), "Stuck key");
        configuredMovement(control, player, settings);
        temporaryState(control, player, settings);
        System.out.println("Movement ground, cancellation, jump and manual ownership checks passed");
    }

    private static void configuredMovement(Movement control, Object player, Object settings) throws Exception {
        Map<String, String> values = new HashMap<>();
        values.put("visual_sprint_min_food", "12");
        values.put("visual_no_jump_delay_delay", "4");
        control.configure(ModuleOptions.parse(values));
        Object food = get(player, "food");
        set(food, "level", 11);
        control.tick(player, settings, true, true);
        check(!running(player), "Ignored minimum hunger level");
        set(food, "level", 12);
        control.tick(player, settings, true, true);
        check(running(player), "Hunger threshold should be inclusive");
        set(food, "level", 11);
        control.tick(player, settings, true, true);
        check(!running(player), "Owned sprint kept running below the configured threshold");
        set(player, "sprinting", true);
        control.tick(player, settings, true, true);
        check(running(player), "Cancelled manual sprint because of a configured threshold");
        set(player, "sprinting", false);

        Object jumpKey = get(settings, "ac");
        set(player, "bn", 8);
        control.tick(player, settings, false, true);
        check((Integer) get(player, "bn") == 8, "Cooldown changed without jump input");
        set(jumpKey, "h", true);
        control.tick(player, settings, false, true);
        check((Integer) get(player, "bn") == 4, "Configured cooldown cap missing");
        set(player, "bn", 2);
        control.tick(player, settings, false, true);
        check((Integer) get(player, "bn") == 2, "Increased a shorter cooldown");
        control.configure(ModuleOptions.defaults());
        control.tick(player, settings, false, true);
        check((Integer) get(player, "bn") == 0 && (Integer) get(player, "jumps") == 0,
                "Default cooldown changed or input generated");
        set(jumpKey, "h", false);
        control.tick(player, settings, true, false);
        check(running(player), "Default hunger threshold did not return");
        control.release();
    }

    private static boolean running(Object player) throws Exception {
        return (Boolean) get(player, "sprinting");
    }

    private static void temporaryState(Movement control, Object player, Object settings) throws Exception {
        Object food = get(player, "food");
        control.tick(player, settings, true, true);
        check(running(player), "Missing sprint before transient state");
        set(player, "food", null);
        control.tick(player, settings, true, true);
        check(!running(player) && control.supportsSprint(), "Missing hunger state retired sprint");
        set(player, "food", food);
        for (String name : new String[]{"ac", "ad", "ae"}) {
            Object key = get(settings, name);
            control.tick(player, settings, true, true);
            check(running(player), "Did not recover sprint with " + name);
            set(settings, name, null);
            control.tick(player, settings, true, true);
            check(!running(player) && control.supportsSprint() && control.supportsNoJumpDelay(),
                    "Reloading a key left stale movement or disabled controls " + name);
            set(settings, name, key);
        }
        Object jump = get(settings, "ac");
        set(jump, "h", true);
        set(player, "bn", 11);
        control.tick(player, settings, false, true);
        check((Integer) get(player, "bn") == 11, "Shortened a non-vanilla jump lock");
        set(player, "bn", 10);
        control.tick(player, settings, false, true);
        check((Integer) get(player, "bn") == 0, "Cooldown did not recover after key replacement");
        set(jump, "h", false);
        control.tick(player, settings, true, true);
        control.tick(null, null, false, false);
        check(!running(player), "Player transition left our sprint enabled");
    }

    private static Field field(Object owner, String name) throws Exception {
        Field field = owner.getClass().getField(name);
        field.setAccessible(true);
        return field;
    }

    private static Object get(Object owner, String name) throws Exception {
        return field(owner, name).get(owner);
    }

    private static void set(Object owner, String name, Object value) throws Exception {
        field(owner, name).set(owner, value);
    }

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
}
