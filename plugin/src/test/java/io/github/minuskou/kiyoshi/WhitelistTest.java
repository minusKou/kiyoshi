package io.github.minuskou.kiyoshi;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Optional;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class WhitelistTest {
    @TempDir
    Path folder;

    @Test
    void findsNamesHoweverTheyAreCapitalised() throws IOException {
        Path file = Files.writeString(folder.resolve("list.txt"), "# comment\nAlice\n\n.Cool_Guy\n");
        Whitelist whitelist = new Whitelist(file);
        whitelist.reload();

        assertEquals(2, whitelist.size());
        assertEquals(Optional.of("Alice"), whitelist.find("aLICE"));
        assertEquals(Optional.of(".Cool_Guy"), whitelist.find(".Cool_Guy"));
        assertEquals(Optional.empty(), whitelist.find("Bob"));
        assertEquals(Optional.empty(), whitelist.find("# comment"));
    }

    @Test
    void picksUpChangesAndKeepsTheLastListWhenTheFileIsGone() throws IOException {
        Path file = folder.resolve("list.txt");
        Whitelist whitelist = new Whitelist(file);
        assertThrows(IOException.class, whitelist::reload);
        assertEquals(Optional.empty(), whitelist.find("Alice"));

        Files.writeString(file, "Alice\n");
        whitelist.reload();
        Files.writeString(file, "Bob\n");
        whitelist.reload();
        assertEquals(Optional.empty(), whitelist.find("Alice"));

        Files.delete(file);
        assertThrows(IOException.class, whitelist::reload);
        assertEquals(Optional.of("Bob"), whitelist.find("Bob"));
    }
}
