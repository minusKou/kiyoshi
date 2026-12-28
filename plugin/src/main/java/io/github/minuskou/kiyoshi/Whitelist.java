package io.github.minuskou.kiyoshi;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Optional;

/** The names the bot has approved, one per line in a file that the bot writes. */
final class Whitelist {
    private final Path file;
    private volatile List<String> names = List.of();

    Whitelist(Path file) {
        this.file = file;
    }

    /** Reads the file again. If that fails, the last list that worked stays in use. */
    void reload() throws IOException {
        names = Files.readAllLines(file).stream()
                .map(String::strip)
                .filter(line -> !line.isEmpty() && !line.startsWith("#"))
                .toList();
    }

    int size() {
        return names.size();
    }

    /** Finds a name the way it was written in Discord, ignoring capital letters. */
    Optional<String> find(String name) {
        return names.stream().filter(name::equalsIgnoreCase).findFirst();
    }
}
