package moo.agent;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.lang.instrument.Instrumentation;

/** Minimal startup probe. It neither inspects nor changes the host JVM. */
public final class ProbeAgent {
    private ProbeAgent() {
    }

    public static void premain(String markerFile, Instrumentation instrumentation) {
        if (markerFile == null || markerFile.isEmpty()) {
            return;
        }
        Path marker = Paths.get(markerFile);
        try {
            Files.write(marker, "premain reached\n".getBytes(StandardCharsets.UTF_8));
        } catch (IOException exception) {
            throw new IllegalStateException("Could not write the startup marker", exception);
        }
    }
}
