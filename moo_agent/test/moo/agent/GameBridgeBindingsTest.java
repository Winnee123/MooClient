package moo.agent;

import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;

/** Checks 1.8.9 descriptors without starting a client or touching runtime values. */
public final class GameBridgeBindingsTest {
    private GameBridgeBindingsTest() {}

    public static void main(String[] args) throws Exception {
        if (args.length < 2) throw new IllegalArgumentException("game jar and libraries path required");
        List<URL> jars = new ArrayList<URL>();
        jars.add(Paths.get(args[0]).toUri().toURL());
        for (int i = 1; i < args.length; i++) {
            Path root = Paths.get(args[i]);
            if (!Files.isDirectory(root)) continue;
            try (Stream<Path> files = Files.walk(root)) {
                files.filter(path -> path.toString().endsWith(".jar"))
                        .forEach(path -> {
                            try { jars.add(path.toUri().toURL()); }
                            catch (Exception error) { throw new IllegalArgumentException(error); }
                        });
            }
        }
        try (URLClassLoader loader = new URLClassLoader(jars.toArray(new URL[0]),
                GameBridgeBindingsTest.class.getClassLoader())) {
            Class<?> minecraft = Class.forName("ave", false, loader);
            Class<?> bindingsType = Class.forName("moo.agent.GameBridge$Bindings");
            Method resolve = bindingsType.getDeclaredMethod("resolve", Class.class);
            resolve.setAccessible(true);
            Object bindings;
            try {
                bindings = resolve.invoke(null, minecraft);
            } catch (InvocationTargetException failure) {
                throw new AssertionError("Vanilla 1.8.9 bindings did not resolve", failure.getCause());
            }
            Field height = member(bindingsType, bindings, "height");
            Field hitType = member(bindingsType, bindings, "hitType");
            Field world = member(bindingsType, bindings, "world");
            Field player = member(bindingsType, bindings, "player");
            checkHudDetails(loader, player.getType());
            Movement movement = new Movement(player.getType(), member(bindingsType, bindings, "gameSettings").getType());
            if (!movement.supportsSprint() || !movement.supportsNoJumpDelay()) {
                throw new AssertionError("Vanilla movement layout changed");
            }
            Class<?> options = member(bindingsType, bindings, "gameSettings").getType();
            LocalModules local = new LocalModules(minecraft, player.getType(), options);
            int expected = ~2;
            if (local.supported() != expected) {
                throw new AssertionError("Optional 1.8.9 mappings differ by 0x"
                        + Integer.toHexString(expected ^ local.supported()));
            }
            int privateOnly = LocalChest.CHEST_STEALER | InventoryTools.REFILL | InventoryTools.INV_MANAGER
                    | LocalConsumables.AUTO_SOUP | LocalConsumables.AUTO_POT | LocalModules.TIMER;
            if (local.available() != (expected & ~privateOnly)) {
                throw new AssertionError("Offline features offered without a private world");
            }
            System.out.println("Verified " + Integer.bitCount(expected) + " optional bindings");
            Method turn = methodMember(bindingsType, bindings, "turn");
            if (!"K".equals(height.getName()) || height.getType() != float.class
                    || !"a".equals(hitType.getName()) || !hitType.getType().isEnum()
                    || !"f".equals(world.getName()) || !"h".equals(player.getName())
                    || !"c".equals(turn.getName()) || !"pk".equals(turn.getDeclaringClass().getName())
                    || turn.getReturnType() != void.class
                    || turn.getParameterTypes().length != 2
                    || turn.getParameterTypes()[0] != float.class
                    || turn.getParameterTypes()[1] != float.class) {
                throw new AssertionError("Vanilla 1.8.9 layout changed");
            }
        }
        System.out.println("Vanilla 1.8.9 reflection bindings passed");
    }

    private static void checkHudDetails(ClassLoader loader, Class<?> player) throws Exception {
        Class<?> entity = Class.forName("pk", false, loader);
        HudDetails living = new HudDetails(player, entity);
        HudDetails.Dropped item = new HudDetails.Dropped(Class.forName("uz", false, loader));
        if (living.health.getReturnType() != float.class || living.maxHealth.getReturnType() != float.class
                || living.text.getReturnType() != String.class || living.equipmentName.getReturnType() != String.class
                || living.particles.getReturnType() != boolean.class || living.effectName.getReturnType() != String.class
                || !"auq".equals(living.team.getReturnType().getName())
                || item.count.getType() != int.class || item.id.getReturnType() != int.class
                || item.stack.getReturnType() != living.equipment.getReturnType()) {
            throw new AssertionError("Unexpected visible entity metadata layout");
        }
        new VisibleHud.Impact(Class.forName("auh", false, loader));
        VisibleHud.field(Class.forName("aky", false, loader), float.class, "lidAngle", "j");
        VisibleHud.field(Class.forName("alf", false, loader), float.class, "lidAngle", "a");
        System.out.println("Verified visible HUD details and impact descriptors");
    }

    private static Field member(Class<?> bindingsType, Object bindings, String name)
            throws ReflectiveOperationException {
        Field member = bindingsType.getDeclaredField(name);
        member.setAccessible(true);
        return (Field) member.get(bindings);
    }

    private static Method methodMember(Class<?> bindingsType, Object bindings, String name)
            throws ReflectiveOperationException {
        Field member = bindingsType.getDeclaredField(name);
        member.setAccessible(true);
        return (Method) member.get(bindings);
    }
}
