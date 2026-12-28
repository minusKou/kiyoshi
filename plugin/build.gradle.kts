plugins {
    java
}

group = "io.github.minuskou"
version = "0.1.0"

val velocity = "com.velocitypowered:velocity-api:4.4.1"

repositories {
    mavenCentral()
    maven("https://repo.papermc.io/repository/maven-public/")
}

dependencies {
    compileOnly(velocity)
    annotationProcessor(velocity)

    testImplementation(platform("org.junit:junit-bom:6.1.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile> {
    options.encoding = "UTF-8"
    options.release = 25
}

tasks.test {
    useJUnitPlatform()
}

// Keeps the file name the same for every version, so updating is a plain copy.
tasks.jar {
    archiveVersion = ""
}
