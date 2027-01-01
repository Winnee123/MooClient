package moo.agent;

/** No game, profile, graphics context or native DLL required. */
public final class VisualSettingsTest {
    private static class Settings {
        float aJ = 0.6f;
    }

    private static final class WrappedSettings extends Settings {}

    private static final class NamedSettings {
        private float gammaSetting = 0.0f;
    }

    private static final class Unsupported {
        static float aJ = 0.2f;
        final float gammaSetting = 0.1f;
    }

    private static final class Player {
        int hurtTime = 8;
        int maxHurtTime = 10;
        float attackedAtYaw = 15.0f;
    }

    private static final class Potion {
        static final Potion confusion = new Potion();
    }

    private static final class View {
        boolean inPortal, nausea = true;
        float prevTimeInPortal = 0.5f;
        float timeInPortal = prevTimeInPortal + 1f / 150f;
        int portalCounter = 4;
        public boolean isPotionActive(Potion potion) {
            return nausea && potion == Potion.confusion;
        }
    }

    public static void main(String[] args) {
        Object game = new Object();
        Player player = new Player();
        WrappedSettings first = new WrappedSettings();
        WrappedSettings second = new WrappedSettings();
        second.aJ = 1.0f;
        VisualSettings visuals = new VisualSettings(game.getClass(), Player.class, first.getClass());
        check(visuals.supported() == VisualSettings.FULLBRIGHT, "Unexpected capability");
        visuals.tick(game, player, first, VisualSettings.NO_HURT_CAM);
        check(first.aJ == 0.6f && player.hurtTime == 8 && player.maxHurtTime == 10
                && player.attackedAtYaw == 15.0f, "Unsupported controls changed gameplay");

        for (int i = 0; i < 8; i++) visuals.tick(game, player, first, VisualSettings.FULLBRIGHT);
        check(first.aJ == 10.0f, "Brightness not applied");
        visuals.tick(game, player, second, VisualSettings.FULLBRIGHT);
        check(first.aJ == 0.6f && second.aJ == 10.0f, "Settings replacement leaked brightness");
        visuals.tick(game, player, second, 0);
        check(second.aJ == 1.0f, "Disable did not restore gamma");
        visuals.tick(game, player, first, VisualSettings.FULLBRIGHT, 725, 100);
        check(first.aJ == 7.25f, "Configured gamma ignored");
        visuals.tick(game, player, first, VisualSettings.FULLBRIGHT, 250, 100);
        check(first.aJ == 2.5f, "Live gamma reduction ignored");
        visuals.release();
        check(first.aJ == 0.6f, "Live gamma reduction lost original slider");
        visuals.update(game, player, first, VisualSettings.FULLBRIGHT, 460, 100, 500, 0L);
        check(first.aJ == 0.6f, "Fade start jumped");
        visuals.update(game, player, first, VisualSettings.FULLBRIGHT, 460, 100, 500, 250000000L);
        check(Math.abs(first.aJ - 2.6f) < 0.001f, "Half fade");
        visuals.update(game, player, first, VisualSettings.FULLBRIGHT, 460, 100, 500, 500000000L);
        check(first.aJ == 4.6f, "Fade target");
        visuals.update(game, player, first, 0, 460, 100, 500, 550000000L);
        visuals.update(game, player, first, 0, 460, 100, 500, 800000000L);
        check(Math.abs(first.aJ - 2.6f) < 0.001f, "Fade out");
        visuals.update(game, player, first, 0, 460, 100, 500, 1050000000L);
        check(first.aJ == 0.6f, "Fade out must restore exact original gamma");
        visuals.update(game, player, first, VisualSettings.FULLBRIGHT, 460, 100, 500, 1250000000L);
        visuals.update(game, player, first, VisualSettings.FULLBRIGHT, 460, 100, 500, 1450000000L);
        visuals.release();
        check(first.aJ == 0.6f, "Shutdown must not leave a partial fade");

        visuals.tick(game, player, first, VisualSettings.FULLBRIGHT);
        first.aJ = 0.38f;
        visuals.tick(game, player, first, VisualSettings.FULLBRIGHT);
        visuals.tick(game, null, first, VisualSettings.FULLBRIGHT);
        check(first.aJ == 0.38f, "World exit lost the updated slider preference");
        visuals.tick(game, player, first, VisualSettings.FULLBRIGHT);
        first.aJ = 0.45f;
        visuals.release();
        visuals.release();
        check(first.aJ == 0.45f, "Release overwrote an external change");
        first.aJ = 15.0f;
        visuals.tick(game, player, first, VisualSettings.FULLBRIGHT);
        check(first.aJ == 15.0f, "Reduced a higher existing gamma");

        NamedSettings named = new NamedSettings();
        VisualSettings readable = new VisualSettings(game.getClass(), Player.class, named.getClass());
        readable.tick(game, player, named, VisualSettings.FULLBRIGHT);
        check(named.gammaSetting == 10.0f, "Named layout failed");
        readable.release();
        check(named.gammaSetting == 0.0f, "Lost a zero gamma preference");
        VisualSettings unsupported = new VisualSettings(game.getClass(), Player.class, Unsupported.class);
        unsupported.tick(game, player, new Unsupported(), VisualSettings.FULLBRIGHT);
        check(unsupported.supported() == 0 && Unsupported.aJ == 0.2f, "Unsafe field accepted");
        View view = new View();
        VisualSettings effects = new VisualSettings(game.getClass(), View.class, Unsupported.class);
        check(effects.supported() == VisualSettings.ANTI_DEBUFF, "Distortion independent of gamma");
        effects.tick(game, view, null, 0);
        check(view.timeInPortal > 0.5f, "Disabled distortion filter");
        view.inPortal = true;
        effects.tick(game, view, null, VisualSettings.ANTI_DEBUFF);
        check(view.timeInPortal > 0.5f && view.inPortal, "Changed portal animation");
        view.inPortal = false;
        view.timeInPortal = view.prevTimeInPortal + 0.0125f;
        effects.tick(game, view, null, VisualSettings.ANTI_DEBUFF);
        check(view.timeInPortal > 0.5f, "Changed a portal step");
        view.nausea = false;
        view.timeInPortal = view.prevTimeInPortal + 1f / 150f;
        effects.tick(game, view, null, VisualSettings.ANTI_DEBUFF);
        check(view.timeInPortal > 0.5f, "Distortion without nausea");
        view.nausea = true;
        effects.tick(game, view, null, VisualSettings.ANTI_DEBUFF);
        check(view.timeInPortal == 0 && view.prevTimeInPortal == 0 && view.portalCounter == 4
                && view.nausea, "Modified more than the visual samples");
        effects.tick(game, view, null, VisualSettings.ANTI_DEBUFF, 1000, 50);
        float original = 0.5f + 1f / 150f;
        check(view.timeInPortal == original * 0.5f && view.prevTimeInPortal == 0.25f,
                "Changing reduction must use original samples");
        effects.tick(game, view, null, VisualSettings.ANTI_DEBUFF, 1000, 50);
        check(view.timeInPortal == original * 0.5f, "Reduction compounded within a tick");
        view.prevTimeInPortal = view.timeInPortal;
        view.timeInPortal += 1f / 150f;
        effects.tick(game, view, null, VisualSettings.ANTI_DEBUFF, 1000, 50);
        check(Math.abs(view.timeInPortal - (original + 1f / 150f) * 0.5f) < 1e-6, "Reduced the ramp twice");
        effects.tick(game, view, null, 0);
        check(Math.abs(view.timeInPortal - (original + 1f / 150f)) < 1e-6 && view.prevTimeInPortal == original,
                "Disabling did not restore nausea samples");
        effects.tick(game, view, null, VisualSettings.ANTI_DEBUFF, 1000, 25);
        view.timeInPortal = 0.9f;
        view.prevTimeInPortal = 0.8f;
        effects.release();
        check(view.timeInPortal == 0.9f && view.prevTimeInPortal == 0.8f, "Overwrote another camera effect");
        System.out.println("Fullbright gamma, restoration and nausea-only visual checks passed");
    }

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
}
