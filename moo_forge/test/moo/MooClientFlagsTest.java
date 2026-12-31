package moo;

public final class MooClientFlagsTest {
    private MooClientFlagsTest() {}

    public static void main(String[] args) {
        check(MooClient.aimFlags(true, true, false, true, false, true)
                == ((1 << 0) | (1 << 1) | (1 << 3) | (1 << 5)), "Aim bits");
        check(MooClient.aimFlags(false, false, true, false, true, false)
                == ((1 << 2) | (1 << 4)), "Aim disabled/menu bits");
        check(MooClient.jumpFlags(true, true, true, true, false, false, false, false, false)
                == 15, "Jump playable state bits");
        check(MooClient.jumpFlags(false, false, false, false, true, true, true, true, true)
                == 496, "Jump cancellation bits");
    }

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
}
