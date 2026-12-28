package io.github.minuskou.kiyoshi;

import com.google.inject.Inject;
import com.velocitypowered.api.event.ResultedEvent.ComponentResult;
import com.velocitypowered.api.event.Subscribe;
import com.velocitypowered.api.event.connection.LoginEvent;
import com.velocitypowered.api.event.proxy.ProxyInitializeEvent;
import com.velocitypowered.api.plugin.Plugin;
import com.velocitypowered.api.plugin.annotation.DataDirectory;
import com.velocitypowered.api.proxy.Player;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Properties;
import java.util.UUID;
import net.kyori.adventure.text.minimessage.MiniMessage;
import net.kyori.adventure.text.minimessage.tag.resolver.Placeholder;
import org.slf4j.Logger;

@Plugin(
        id = "kiyoshi-whitelist",
        name = "Kiyoshi Whitelist",
        version = "0.1.0",
        description = "Only lets in players approved by the Kiyoshi Discord bot",
        authors = {"minusKou"})
public final class KiyoshiPlugin {
    private final Logger logger;
    private final Path folder;
    private final Whitelist whitelist;
    private final Properties messages = new Properties();

    @Inject
    public KiyoshiPlugin(Logger logger, @DataDirectory Path folder) {
        this.logger = logger;
        this.folder = folder;
        this.whitelist = new Whitelist(folder.resolve("whitelist.txt"));
    }

    @Subscribe
    public void onStart(ProxyInitializeEvent event) throws IOException {
        Path config = folder.resolve("config.properties");
        try (InputStream defaults = getClass().getResourceAsStream("/config.properties")) {
            if (Files.notExists(config)) {
                Files.createDirectories(folder);
                Files.copy(defaults, config);
            }
        }
        try (var reader = Files.newBufferedReader(config)) {
            messages.load(reader);
        }

        reload();
        logger.info("{} players are whitelisted.", whitelist.size());
    }

    @Subscribe
    public void onLogin(LoginEvent event) {
        if (!event.getResult().isAllowed()) {
            return;
        }

        reload();
        Player player = event.getPlayer();
        String name = player.getUsername();
        String listed = whitelist.find(name).orElse(null);

        if (listed == null || isFakeBedrock(name, player.getUniqueId())) {
            refuse(event, "not-whitelisted", name, "");
        } else if (!listed.equals(name)) {
            // On an offline server, "Alice" and "alice" are two different players.
            refuse(event, "wrong-spelling", name, listed);
        }
    }

    /** Only Floodgate gives out names with a dot, along with IDs that start with zeros. */
    static boolean isFakeBedrock(String name, UUID id) {
        return name.startsWith(".") && id.getMostSignificantBits() != 0;
    }

    private void reload() {
        try {
            whitelist.reload();
        } catch (IOException error) {
            logger.error(
                    "Can't read the whitelist, so the last known one stays in use ({} players). "
                            + "Is WHITELIST_FILE in the bot's .env set to this file? {}",
                    whitelist.size(),
                    error.toString());
        }
    }

    private void refuse(LoginEvent event, String message, String name, String listed) {
        logger.info("Refused {}: {}", name, message);
        event.setResult(ComponentResult.denied(MiniMessage.miniMessage()
                .deserialize(
                        messages.getProperty(message, "You're not on the whitelist."),
                        Placeholder.unparsed("name", name),
                        Placeholder.unparsed("listed", listed))));
    }
}
