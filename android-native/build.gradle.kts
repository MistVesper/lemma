import java.io.ByteArrayOutputStream
import java.util.Properties
import javax.inject.Inject
import javax.xml.parsers.DocumentBuilderFactory
import org.jetbrains.kotlin.gradle.ExperimentalKotlinGradlePluginApi
import org.jetbrains.kotlin.gradle.dsl.ReturnValueCheckerMode
import org.w3c.dom.Element

plugins {
    alias(libs.plugins.androidApplication)
    alias(libs.plugins.kotlinSerialization)
    alias(libs.plugins.composeCompiler)
    alias(libs.plugins.kover)
    alias(libs.plugins.detekt)
}

val designTokensDir = layout.buildDirectory.dir("generated/source/tokens")
val i18nGeneratedDir = layout.buildDirectory.dir("generated/source/i18n")

val generateDesignTokens =
    tasks.register<Exec>("generateDesignTokens") {
        workingDir = rootProject.projectDir
        commandLine("node", "scripts/design-token/gen-tokens.ts")
        inputs.file(rootProject.file("design/tokens.json"))
        inputs.dir(rootProject.file("scripts/design-token"))
        inputs.dir(rootProject.file("scripts/shared"))
        outputs.dir(designTokensDir)
        val outputDir = designTokensDir.get().asFile
        doFirst { outputDir.deleteRecursively() }
    }

val generateStrings =
    tasks.register<Exec>("generateStrings") {
        workingDir = rootProject.projectDir
        commandLine("node", "scripts/i18n/gen-i18n.ts")
        inputs.dir(rootProject.file("i18n/messages"))
        inputs.dir(rootProject.file("scripts/i18n"))
        inputs.dir(rootProject.file("scripts/features"))
        inputs.dir(rootProject.file("scripts/shared"))
        inputs.file(rootProject.file("docs/features/features.yaml"))
        outputs.file("src/main/res/values/strings.xml")
        outputs.file("src/main/res/values-zh/strings.xml")
        outputs.dir(rootProject.file("web/src/i18n/locales"))
        outputs.dir(i18nGeneratedDir)
        val outputDir = i18nGeneratedDir.get().asFile
        doFirst { outputDir.deleteRecursively() }
    }

val androidAbiToRustTarget =
    mapOf(
        "arm64-v8a" to "aarch64-linux-android",
        "armeabi-v7a" to "armv7-linux-androideabi",
        "x86" to "i686-linux-android",
        "x86_64" to "x86_64-linux-android",
    )
val allAndroidAbis = androidAbiToRustTarget.keys.toList()
val lemmaRustProfile = providers.gradleProperty("lemma.rust.profile").orElse("debug").get()
val lemmaAndroidAbis =
    providers.gradleProperty("lemma.android.abis").orNull?.let { raw ->
        if (raw == "all") {
            allAndroidAbis
        } else {
            val parsed = raw.split(',').map(String::trim).filter(String::isNotEmpty)
            require(parsed.isNotEmpty() && parsed.all { it in allAndroidAbis }) {
                "lemma.android.abis must be 'all' or a comma-separated subset of $allAndroidAbis (got '$raw')"
            }
            parsed
        }
    }
        ?: providers
            .gradleProperty("android.injected.build.abi")
            .orNull
            ?.split(',')
            ?.map(String::trim)
            ?.firstOrNull { it in allAndroidAbis }
            ?.let(::listOf)
        ?: if (lemmaRustProfile == "release") allAndroidAbis else listOf("arm64-v8a")
val lemmaAndroidRustTargets = lemmaAndroidAbis.map(androidAbiToRustTarget::getValue)
val lemmaHostLibPath =
    "target/debug/" +
        when {
            org.gradle.internal.os.OperatingSystem.current().isWindows -> "lemma_uniffi.dll"
            org.gradle.internal.os.OperatingSystem.current().isMacOsX -> "liblemma_uniffi.dylib"
            else -> "liblemma_uniffi.so"
        }
val androidSdkDir =
    rootProject
        .file("local.properties")
        .takeIf { it.isFile }
        ?.let { localProps ->
            val props = Properties()
            localProps.inputStream().use { stream -> props.load(stream) }
            props.getProperty("sdk.dir")
        }
        ?.takeIf(String::isNotBlank) ?: System.getenv("ANDROID_HOME")?.takeIf(String::isNotBlank)
val androidNdkVersion = libs.versions.android.ndk.get()
val androidNdkDir = androidSdkDir?.let { sdk -> File(sdk, "ndk/$androidNdkVersion") }

val uniffiGeneratedDir = layout.buildDirectory.dir("generated/source/uniffi")
val lemmaJniLibsDir = layout.projectDirectory.dir("src/main/jniLibs")
val lemmaRustCrates =
    listOf(
        "lemma-core",
        "lemma-surface",
        "lemma-fs",
        "lemma-http",
        "lemma-ai",
        "lemma-provider",
        "lemma-session",
        "lemma-workspace",
        "lemma-tool",
        "lemma-engine",
        "lemma-uniffi",
    )

fun Task.registerLemmaRustInputs() {
    inputs.file(rootProject.file("Cargo.toml"))
    inputs.file(rootProject.file("Cargo.lock"))
    inputs.file(rootProject.file("rust-toolchain.toml"))
    inputs.file(rootProject.file(".cargo/config.toml"))
    inputs.dir(rootProject.file("crates/lemma-provider/presets"))
    lemmaRustCrates.forEach { crate ->
        inputs.dir(rootProject.file("crates/$crate/src"))
        inputs.file(rootProject.file("crates/$crate/Cargo.toml"))
        rootProject.file("crates/$crate/build.rs").takeIf(File::isFile)?.let(inputs::file)
    }
}

kotlin {
    @OptIn(ExperimentalKotlinGradlePluginApi::class)
    returnValueCheckerMode = ReturnValueCheckerMode.Full
    compilerOptions {
        allWarningsAsErrors = true
    }
}

android {
    namespace = "io.github.mistvesper.lemma"
    ndkVersion = androidNdkVersion
    compileSdk {
        version =
            release(libs.versions.android.compileSdk.get().toInt()) {
                minorApiLevel = libs.versions.android.compileSdkMinor.get().toInt()
            }
    }

    defaultConfig {
        applicationId = "io.github.mistvesper.lemma"
        minSdk = libs.versions.android.minSdk.get().toInt()
        targetSdk = libs.versions.android.targetSdk.get().toInt()
        versionCode = 1
        versionName = "1.0"
    }
    sourceSets {
        named("main") {
            kotlin.directories.add(designTokensDir.get().asFile.path)
            kotlin.directories.add(i18nGeneratedDir.get().asFile.path)
            kotlin.directories.add(uniffiGeneratedDir.get().asFile.path)
        }
    }
    bundle {
        language {
            enableSplit = false
        }
    }
    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_21
        targetCompatibility = JavaVersion.VERSION_21
    }
    buildFeatures {
        compose = true
    }
    testOptions {
        unitTests {
            isIncludeAndroidResources = true
        }
    }
    lint {
        warningsAsErrors = true
        checkDependencies = true
        disable += setOf("AndroidGradlePluginVersion", "GradleDependency", "NewerVersionAvailable")
    }
}

dependencies {
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.navigation.compose)
    implementation(libs.compose.runtime)
    implementation(libs.compose.foundation)
    implementation(libs.compose.material3)
    implementation(libs.compose.ui)
    implementation(libs.kotlinx.coroutines.android)
    implementation(libs.kotlinx.serialization.core)
    implementation(libs.markdown.renderer)
    implementation(libs.markdown.renderer.m3)
    implementation(libs.highlights)
    implementation(variantOf(libs.jna) { artifactType("aar") })
    runtimeOnly(libs.rustls.platform.verifier)
    debugImplementation(libs.compose.uiTestManifest)

    testImplementation(libs.kotlin.test.junit)
    testImplementation(libs.kotlinx.coroutines.test)
    testImplementation(libs.jna)
    testImplementation(libs.okhttp.mockwebserver)
    testImplementation(libs.robolectric)
    testImplementation(libs.compose.uiTestJunit4)
    testImplementation(libs.androidx.test.espresso.core)

    detektPlugins(libs.compose.rules.detekt)
}

composeCompiler {
    stabilityConfigurationFiles.add(layout.projectDirectory.file("compose-stability.conf"))
}

detekt {
    buildUponDefaultConfig = true
    config.setFrom(layout.projectDirectory.file("detekt.yml"))
}

kover {
    currentProject {
        instrumentation {
            disabledForTestTasks.add("testReleaseUnitTest")
        }
    }
    reports {
        filters {
            excludes {
                packages(
                    "io.github.mistvesper.lemma.core",
                    "io.github.mistvesper.lemma.surface",
                    "io.github.mistvesper.lemma.uniffi",
                )
                classes(
                    "io.github.mistvesper.lemma.theme.LemmaColorScheme",
                    "io.github.mistvesper.lemma.theme.LemmaTypography",
                    "io.github.mistvesper.lemma.theme.LemmaShapes",
                    "io.github.mistvesper.lemma.theme.LemmaTokensKt",
                    "io.github.mistvesper.lemma.i18n.ModelFeatureResourcesKt",
                )
                // Serialization plugin generates synthetic constructor code unreachable in tests.
                annotatedBy("kotlinx.serialization.Serializable")
            }
        }
    }
}

val journeyRepliesDir = rootProject.file("e2e/replies")

val buildLemmaUniffiHost =
    tasks.register<Exec>("buildLemmaUniffiHost") {
        workingDir = rootProject.projectDir
        commandLine("cargo", "build", "-p", "lemma-uniffi")
        registerLemmaRustInputs()
        outputs.file(rootProject.file(lemmaHostLibPath))
    }

tasks.withType<Test>().configureEach {
    dependsOn(buildLemmaUniffiHost)
    inputs.file(rootProject.file(lemmaHostLibPath))
    inputs.dir(journeyRepliesDir)
    jvmArgs(
        "--add-opens=java.base/jdk.internal.access=ALL-UNNAMED",
        "--add-opens=java.base/jdk.internal.ref=ALL-UNNAMED",
        "--enable-native-access=ALL-UNNAMED",
    )
    listOf("lemma_core", "lemma_surface", "lemma_uniffi").forEach { component ->
        systemProperty(
            "uniffi.component.$component.libraryOverride",
            rootProject.file(lemmaHostLibPath).absolutePath,
        )
    }
    systemProperty("java.library.path", rootProject.file("target/debug").absolutePath)
    systemProperty("lemma.e2e.repliesDir", journeyRepliesDir.absolutePath)
}

val generateUniffiBindings =
    tasks.register<Exec>("generateUniffiBindings") {
        dependsOn(buildLemmaUniffiHost)
        workingDir = rootProject.projectDir
        commandLine(
            "cargo",
            "run",
            "-p",
            "lemma-uniffi-bindgen",
            "--bin",
            "uniffi-bindgen",
            "--",
            "generate",
            "--library",
            lemmaHostLibPath,
            "--language",
            "kotlin",
            "--no-format",
            "--config",
            "crates/lemma-uniffi/uniffi.toml",
            "--out-dir",
            uniffiGeneratedDir.get().asFile.absolutePath,
        )
        inputs.file(rootProject.file("crates/lemma-uniffi-bindgen/Cargo.toml"))
        inputs.file(rootProject.file("crates/lemma-uniffi-bindgen/src/main.rs"))
        inputs.file(rootProject.file("crates/lemma-uniffi/uniffi.toml"))
        inputs.file(rootProject.file(lemmaHostLibPath))
        outputs.dir(uniffiGeneratedDir)
        val outputDir = uniffiGeneratedDir.get().asFile
        doFirst { outputDir.deleteRecursively() }
    }

abstract class EnsureAndroidRustTargetsTask : DefaultTask() {
    @get:Inject abstract val execOps: ExecOperations

    @get:Input abstract val targets: ListProperty<String>

    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val toolchainFile: RegularFileProperty

    @get:Internal abstract val repoDir: DirectoryProperty

    @TaskAction
    fun ensureTargets() {
        val workDir = repoDir.get().asFile
        val stdout = ByteArrayOutputStream()
        execOps.exec {
            workingDir = workDir
            commandLine("rustup", "target", "list", "--installed")
            standardOutput = stdout
        }
        val installed =
            stdout
                .toString(Charsets.UTF_8)
                .lineSequence()
                .map(String::trim)
                .filter(String::isNotEmpty)
                .toSet()
        val missing = targets.get().filterNot { it in installed }
        if (missing.isNotEmpty()) {
            execOps.exec {
                workingDir = workDir
                commandLine(listOf("rustup", "target", "add") + missing)
            }
        }
    }
}

val ensureAndroidRustTargets =
    tasks.register<EnsureAndroidRustTargetsTask>("ensureAndroidRustTargets") {
        targets.set(lemmaAndroidRustTargets)
        toolchainFile.set(rootProject.layout.projectDirectory.file("rust-toolchain.toml"))
        repoDir.set(rootProject.layout.projectDirectory)
        outputs.upToDateWhen { false }
    }

val buildLemmaUniffiJniLibs =
    tasks.register<Exec>("buildLemmaUniffiJniLibs") {
        dependsOn(ensureAndroidRustTargets)
        workingDir = rootProject.projectDir
        val expectedNdkVersion = androidNdkVersion
        val ndkDir = androidNdkDir
        ndkDir?.let { environment("ANDROID_NDK_HOME", it.absolutePath) }
        commandLine(
            mutableListOf("cargo", "ndk", "-o", lemmaJniLibsDir.asFile.absolutePath).apply {
                lemmaAndroidAbis.forEach { abi ->
                    add("-t")
                    add(abi)
                }
                add("build")
                add("-p")
                add("lemma-uniffi")
                if (lemmaRustProfile == "release") {
                    add("--release")
                }
            }
        )
        inputs.property("rustProfile", lemmaRustProfile)
        inputs.property("abis", lemmaAndroidAbis)
        inputs.property("ndkVersion", expectedNdkVersion)
        registerLemmaRustInputs()
        outputs.dir(lemmaJniLibsDir)
        val outputDir = lemmaJniLibsDir.asFile
        doFirst {
            if (ndkDir == null || !ndkDir.isDirectory) {
                throw GradleException(
                    "Android NDK $expectedNdkVersion is required at " +
                        "${ndkDir?.absolutePath ?: "<sdk>/ndk/$expectedNdkVersion"}. " +
                        "Install NDK $expectedNdkVersion via Android SDK Manager."
                )
            }
            outputDir.deleteRecursively()
        }
    }

tasks.configureEach {
    if (name == "preBuild" || name.startsWith("detekt")) {
        dependsOn(generateStrings, generateDesignTokens, generateUniffiBindings)
    }
    if (name.startsWith("merge") && name.endsWith("JniLibFolders")) {
        dependsOn(buildLemmaUniffiJniLibs)
    }
}

tasks.register("verifyCoverage") {
    group = "verification"
    description =
        "Fails unless the Kover XML report covers every line, calls every method, and takes every " +
            "branch outside Composable functions."
    dependsOn("koverXmlReport")
    val report = layout.buildDirectory.file("reports/kover/report.xml")
    inputs.file(report)
    doLast {
        fun Element.children(tag: String): List<Element> =
            getElementsByTagName(tag).let { nodes ->
                (0 until nodes.length).map { nodes.item(it) as Element }
            }
        fun Element.count(type: String, attribute: String): Int =
            children("counter")
                .firstOrNull { it.getAttribute("type") == type }
                ?.getAttribute(attribute)
                ?.toInt() ?: 0

        val gaps = mutableListOf<String>()
        val root =
            DocumentBuilderFactory.newInstance()
                .apply {
                    setFeature(
                        "http://apache.org/xml/features/nonvalidating/load-external-dtd",
                        false,
                    )
                }
                .newDocumentBuilder()
                .parse(report.get().asFile)
                .documentElement
        for (pkg in root.children("package")) {
            for (cls in pkg.children("class")) {
                val name = cls.getAttribute("name").replace('/', '.')
                for (method in cls.children("method")) {
                    val where = "$name.${method.getAttribute("name")}"
                    val missedBranches = method.count("BRANCH", "missed")
                    // Compose compiler inserts unreachable branches inside Composable functions.
                    val composable =
                        "Landroidx/compose/runtime/Composer;" in method.getAttribute("desc")
                    if (method.count("INSTRUCTION", "covered") == 0) {
                        gaps += "$where is never called"
                    } else if (missedBranches > 0 && !composable) {
                        gaps += "$where misses $missedBranches branches"
                    }
                }
            }
            for (file in pkg.children("sourcefile")) {
                val missedLines =
                    file
                        .children("line")
                        .filter { it.getAttribute("ci") == "0" && it.getAttribute("mi") != "0" }
                        .map { it.getAttribute("nr") }
                if (missedLines.isNotEmpty()) {
                    val path = "${pkg.getAttribute("name")}/${file.getAttribute("name")}"
                    gaps += "$path misses lines ${missedLines.joinToString()}"
                }
            }
        }
        if (gaps.isNotEmpty()) {
            throw GradleException(gaps.joinToString("\n", prefix = "Coverage gaps:\n"))
        }
    }
}
