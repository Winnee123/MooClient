package moo.agent;

import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.HashSet;
import java.util.Set;
import java.util.UUID;

/** Game-thread filters. Friends are scoped to the current world and never persisted. */
final class TargetRules {
    static final int TEAM = 128, FRIENDS = 256, ANTI_BOT = 512, WEAPONS = 1024;
    private final Set<UUID> friends = new HashSet<UUID>();
    private final Class<?> playerType;
    private final Method team, sameTeam, uuid, keyDown, held, item;
    private final Field ticks, pick, count;
    private final Class<?> sword, axe;
    private Object world;
    private int supported, enabled;
    private boolean armed;
    private String notice = "";
    private ModuleOptions config = ModuleOptions.defaults();

    TargetRules(Class<?> minecraft, Class<?> player, Class<?> settings) {
        this(player, settings, null, null);
    }

    // Synthetic games can supply their own item classes.
    TargetRules(Class<?> player, Class<?> settings, Class<?> swordClass, Class<?> axeClass) {
        team = method(player, "bO", "getTeam");
        playerType = team == null ? player : team.getDeclaringClass();
        sameTeam = teamMethod(playerType);
        uuid = method(playerType, "aK", "getUniqueID");
        ticks = field(playerType, "W", "ticksExisted");
        pick = field(settings, "aj", "keyBindPickBlock");
        keyDown = pick == null ? null : method(pick.getType(), "d", "isKeyDown");
        held = method(player, "bZ", "getHeldItem");
        Class<?> stack = held == null ? null : held.getReturnType();
        count = field(stack, "b", "stackSize");
        item = method(stack, "b", "getItem");
        Class<?> base = item == null ? null : item.getReturnType();
        sword = weapon(base, swordClass, "aay", "ItemSword");
        axe = weapon(base, axeClass, "yl", "ItemAxe");
        if (sameTeam != null) supported |= TEAM;
        if (uuid != null && uuid.getReturnType() == UUID.class) {
            if (ticks != null && ticks.getType() == int.class) supported |= ANTI_BOT;
            if (keyDown != null && keyDown.getReturnType() == boolean.class) supported |= FRIENDS;
        }
        if (sword != null && axe != null && count != null && count.getType() == int.class)
            supported |= WEAPONS;
    }

    int supported() {
        return supported;
    }

    void configure(ModuleOptions opts) {
        config = opts == null ? ModuleOptions.defaults() : opts;
        if (config.on("friends", "lock")) armed = false;
        if (!config.on("friends", "notify")) notice = "";
    }

    void tick(Object level, Object player, Object options, Object pointedPlayer, int flags) {
        if (world != level) {
            release();
            world = level;
        }
        enabled = level == null ? 0 : flags & supported;
        if ((enabled & FRIENDS) == 0 || player == null || options == null || config.on("friends", "lock")) {
            armed = false;
            notice = "";
            return;
        }
        try {
            Object key = pick.get(options);
            if (key == null) {
                armed = false;
                return;
            }
            boolean down = (Boolean) keyDown.invoke(key);
            boolean pressed = armed && down;
            // Consume every press, even one that began over empty space.
            armed = !down;
            if (!pressed || player == pointedPlayer || !playerType.isInstance(pointedPlayer)) return;
            UUID id = (UUID) uuid.invoke(pointedPlayer);
            if (!valid(id) || id.equals(uuid.invoke(player))) return;
            boolean removed = friends.remove(id);
            if (!removed) friends.add(id);
            if (config.on("friends", "notify")) notice = removed ? "Friend removed" : "Friend added";
        } catch (InvocationTargetException changingKeyOrPlayer) {
            // Retain the current world's protection but require a fresh key
            // release before accepting any edit after a failed input sample.
            armed = false;
            notice = "";
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            armed = false;
            supported &= ~FRIENDS;
        }
    }

    boolean eligible(Object player, Object target) {
        if (player == null || player == target || !playerType.isInstance(target)) return false;
        try {
            if ((enabled & TEAM) != 0) {
                if ((Boolean) sameTeam.invoke(player, target)) return false;
                if (config.on("teams", "require_team")
                        && (team == null || team.invoke(player) == null || team.invoke(target) == null)) return false;
            }
            return filterFlags(target) == 0;
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            return false;
        }
    }

    /** Only two local filter results leave this class. A missing result is omitted. */
    int hudFlags(Object target) {
        if ((enabled & (FRIENDS | ANTI_BOT)) == 0 || !playerType.isInstance(target)) return -1;
        try {
            return filterFlags(target);
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            return -1;
        }
    }

    private int filterFlags(Object target) throws ReflectiveOperationException {
        if ((enabled & (FRIENDS | ANTI_BOT)) == 0) return 0;
        UUID id = (UUID) uuid.invoke(target);
        boolean bot = (enabled & ANTI_BOT) != 0
                && (!valid(id) || ticks.getInt(target) < config.get("anti_bot", "min_ticks"));
        boolean friend = (enabled & FRIENDS) != 0 && friends.contains(id);
        return (bot ? 1 : 0) | (friend ? 2 : 0);
    }

    boolean weaponAllowed(Object player) {
        if ((enabled & WEAPONS) == 0) return true;
        if (player == null) return false;
        try {
            Object stack = held.invoke(player);
            if (stack == null || count.getInt(stack) <= 0) return false;
            Object type = item.invoke(stack);
            return (config.on("weapons", "sword") && sword.isInstance(type))
                    || (config.on("weapons", "axe") && axe.isInstance(type));
        } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
            return false;
        }
    }

    String pollNotice() {
        String result = notice;
        notice = "";
        return result;
    }

    void release() {
        world = null;
        armed = false;
        enabled = 0;
        friends.clear();
        notice = "";
    }

    private static boolean valid(UUID id) {
        return id != null && (id.getLeastSignificantBits() != 0 || id.getMostSignificantBits() != 0);
    }

    private static Method teamMethod(Class<?> player) {
        for (Class<?> type = player; type != null; type = type.getSuperclass()) {
            Method check = method(player, "c", "isOnSameTeam", type);
            if (check != null && check.getReturnType() == boolean.class) return check;
        }
        return null;
    }

    private static Method method(Class<?> owner, String obf, String name, Class<?>... args) {
        if (owner == null) return null;
        try {
            try { return owner.getMethod(obf, args); }
            catch (NoSuchMethodException missing) { return owner.getMethod(name, args); }
        } catch (NoSuchMethodException | RuntimeException | LinkageError unavailable) {
            return null;
        }
    }

    private static Field field(Class<?> owner, String obf, String name) {
        if (owner == null) return null;
        try {
            try { return owner.getField(obf); }
            catch (NoSuchFieldException missing) { return owner.getField(name); }
        } catch (NoSuchFieldException | RuntimeException | LinkageError unavailable) {
            return null;
        }
    }

    private static Class<?> weapon(Class<?> base, Class<?> type, String obf, String name) {
        if (base == null) return null;
        try {
            if (type == null) type = Class.forName("zw".equals(base.getName()) ? obf :
                    "net.minecraft.item." + name, false, base.getClassLoader());
            return base.isAssignableFrom(type) ? type : null;
        } catch (ClassNotFoundException | RuntimeException | LinkageError unavailable) {
            return null;
        }
    }
}
