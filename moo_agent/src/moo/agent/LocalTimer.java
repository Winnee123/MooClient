package moo.agent;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;

/** Controls only the client clock while playing in a private integrated world. */
final class LocalTimer {
    private final Binding binding;
    private Object owner, level, server, player, clock;
    private float applied = 1.0f;
    private boolean displaced;

    LocalTimer(Class<?> game) {
        Binding found = null;
        try {
            found = new Binding(game);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            // An unknown timer or privacy check leaves this control unavailable.
        }
        binding = found;
    }

    boolean supported() {
        return binding != null;
    }

    synchronized void tick(Object game, Object world, boolean enabled, int percent) {
        if (!enabled || binding == null || game == null || world == null
                || percent == 100 || percent < 25 || percent > 200) {
            release();
            return;
        }
        try {
            Object integrated = binding.privateServer(game, world);
            Object current = integrated == null ? null : binding.timer.get(game);
            Object local = binding.player.get(game);
            if (current == null || local == null || (clock != null && (current != clock || owner != game || player != local
                    || world != level || server != integrated))) {
                release();
                return;
            }
            if (displaced) return;
            owner = game;
            player = local;
            level = world;
            server = integrated;
            clock = current;
            // Only adopt a vanilla clock. If someone else changes our value,
            // leave it alone for the rest of this activation.
            if (binding.speed.getFloat(clock) != applied) {
                displaced = true;
                return;
            }
            float next = percent / 100.0f;
            if (next != applied) {
                binding.speed.setFloat(clock, next);
                applied = next;
            }
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            release();
        }
    }

    synchronized void release() {
        try {
            if (clock != null && !displaced && applied != 1.0f && binding.speed.getFloat(clock) == applied) {
                binding.speed.setFloat(clock, 1.0f);
            }
        } catch (IllegalAccessException | RuntimeException | LinkageError unavailable) {
            // Never try to restore a different clock after a world change.
        } finally {
            owner = level = server = player = clock = null;
            applied = 1.0f;
            displaced = false;
        }
    }

    private static final class Binding {
        final Field timer, speed, world, player, screen, focus;
        final Method singleplayer, integrated, shared, paused;

        Binding(Class<?> game) throws ReflectiveOperationException {
            boolean vanilla = "ave".equals(game.getName());
            timer = field(game, vanilla ? "Y" : "timer");
            speed = field(timer.getType(), vanilla ? "d" : "timerSpeed");
            world = field(game, vanilla ? "f" : "theWorld");
            player = field(game, vanilla ? "h" : "thePlayer");
            screen = field(game, vanilla ? "m" : "currentScreen");
            focus = field(game, vanilla ? "r" : "inGameHasFocus");
            singleplayer = method(game, vanilla ? "F" : "isSingleplayer");
            integrated = method(game, vanilla ? "G" : "getIntegratedServer");
            shared = method(integrated.getReturnType(), vanilla ? "b" : "getPublic");
            paused = method(game, vanilla ? "V" : "isGamePaused");
            if (speed.getType() != float.class || Modifier.isFinal(speed.getModifiers())
                    || focus.getType() != boolean.class || singleplayer.getReturnType() != boolean.class
                    || shared.getReturnType() != boolean.class || paused.getReturnType() != boolean.class) {
                throw new NoSuchFieldException("client clock layout");
            }
        }

        Object privateServer(Object game, Object expectedWorld) throws ReflectiveOperationException {
            if (world.get(game) != expectedWorld || screen.get(game) != null
                    || !focus.getBoolean(game) || (Boolean) paused.invoke(game)
                    || !(Boolean) singleplayer.invoke(game)) return null;
            Object current = integrated.invoke(game);
            return current != null && !(Boolean) shared.invoke(current) ? current : null;
        }

        private static Field field(Class<?> owner, String name) throws NoSuchFieldException {
            Field field = owner.getDeclaredField(name);
            if (Modifier.isStatic(field.getModifiers())) throw new NoSuchFieldException(name);
            field.setAccessible(true);
            return field;
        }

        private static Method method(Class<?> owner, String name) throws NoSuchMethodException {
            Method method = owner.getDeclaredMethod(name);
            if (Modifier.isStatic(method.getModifiers())) throw new NoSuchMethodException(name);
            method.setAccessible(true);
            return method;
        }
    }
}
