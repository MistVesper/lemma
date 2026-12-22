import groovy.json.JsonOutput
import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.kotlinMultiplatform)
    alias(libs.plugins.kotlinSerialization)
    alias(libs.plugins.androidMultiplatformLibrary)
    alias(libs.plugins.androidLint)
    alias(libs.plugins.composeMultiplatform)
    alias(libs.plugins.composeCompiler)
    alias(libs.plugins.kover)
    alias(libs.plugins.detekt)
}

val designTokensDir = layout.buildDirectory.dir("generated/source/tokens")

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
        inputs.dir(rootProject.file("scripts/shared"))
        inputs.file(rootProject.file("proto/lemma/v1/errors.proto"))
        outputs.file("src/commonMain/composeResources/values/strings.xml")
        outputs.file("src/commonMain/composeResources/values-zh/strings.xml")
        outputs.dir(rootProject.file("web/src/i18n/locales"))
    }

val hostOs = org.gradle.internal.os.OperatingSystem.current()
val hostArch =
    if (System.getProperty("os.arch") in setOf("aarch64", "arm64")) "aarch_64" else "x86_64"
val protocClassifier =
    when {
        hostOs.isWindows -> "windows-x86_64"
        hostOs.isMacOsX -> "osx-$hostArch"
        else -> "linux-$hostArch"
    }

val protoGenerators = configurations.create("protoGenerators") { isTransitive = false }
val protoGeneratorsDir = layout.buildDirectory.dir("proto-generators")

dependencies {
    protoGenerators(
        variantOf(libs.protoc) {
            classifier(protocClassifier)
            artifactType("exe")
        }
    )
    protoGenerators(libs.connect.kotlin.protocGen)
}

val installProtoGenerators =
    tasks.register<Sync>("installProtoGenerators") {
        val protocName = if (hostOs.isWindows) "protoc.exe" else "protoc"
        from(protoGenerators)
        into(protoGeneratorsDir)
        rename { name ->
            if (name.endsWith(".jar")) "protoc-gen-connect-kotlin.jar" else protocName
        }
        filePermissions { user { execute = true } }
    }

abstract class BufGenerate : Exec() {
    @get:OutputDirectory abstract val outputDir: DirectoryProperty
}

val generateProtoBindings =
    tasks.register<BufGenerate>("generateProtoBindings") {
        val protoDir = rootProject.file("proto")
        workingDir = protoDir
        outputDir.set(layout.buildDirectory.dir("generated/source/bufgen"))
        val outPath =
            outputDir.get().asFile.toRelativeString(protoDir).replace(File.separatorChar, '/')
        val connectPluginJar =
            protoGeneratorsDir
                .get()
                .file("protoc-gen-connect-kotlin.jar")
                .asFile
                .toRelativeString(protoDir)
                .replace(File.separatorChar, '/')
        val template =
            JsonOutput.toJson(
                mapOf(
                    "version" to "v2",
                    "clean" to true,
                    "managed" to
                        mapOf(
                            "enabled" to true,
                            "override" to
                                listOf(
                                    mapOf(
                                        "file_option" to "java_multiple_files",
                                        "value" to true,
                                    ),
                                    mapOf(
                                        "file_option" to "java_package_prefix",
                                        "value" to "io.github.mistvesper.gen",
                                    ),
                                ),
                        ),
                    "plugins" to
                        listOf(
                            mapOf(
                                "protoc_builtin" to "java",
                                "out" to outPath,
                                "opt" to listOf("lite"),
                            ),
                            mapOf(
                                "protoc_builtin" to "kotlin",
                                "out" to outPath,
                                "opt" to listOf("lite"),
                            ),
                            mapOf(
                                "local" to listOf("java", "-jar", connectPluginJar),
                                "out" to outPath,
                            ),
                        ),
                )
            )
        val templateArg = if (hostOs.isWindows) template.replace("\"", "\\\"") else template
        val javaBin = File(System.getProperty("java.home"), "bin")
        val path = listOf(protoGeneratorsDir.get().asFile, javaBin, System.getenv("PATH"))
        environment("PATH", path.joinToString(File.pathSeparator))
        commandLine("buf", "generate", "--template", templateArg)
        inputs.files(installProtoGenerators)
        inputs.dir(rootProject.file("proto/lemma"))
        inputs.file(rootProject.file("proto/buf.yaml"))
    }

kotlin {
    compilerOptions {
        allWarningsAsErrors = true
    }

    android {
        namespace = "io.github.mistvesper.lemma.shared"
        compileSdk {
            version =
                release(libs.versions.android.compileSdk.get().toInt()) {
                    minorApiLevel = libs.versions.android.compileSdkMinor.get().toInt()
                }
        }
        minSdk = libs.versions.android.minSdk.get().toInt()

        compilerOptions {
            jvmTarget = JvmTarget.JVM_11
        }
        androidResources {
            enable = true
        }
        withJava()
        withHostTest {
            isIncludeAndroidResources = true
        }
    }

    sourceSets {
        androidMain {
            kotlin.srcDir(generateProtoBindings)
            kotlin.srcDir(generateDesignTokens)
            kotlin.srcDir("build/generated/source/uniffi")
            dependencies {
                implementation(libs.compose.runtime)
                implementation(libs.compose.foundation)
                implementation(libs.compose.material3)
                implementation(libs.compose.ui)
                implementation(libs.compose.components.resources)
                implementation(libs.androidx.lifecycle.runtime.compose)
                implementation(libs.androidx.lifecycle.viewmodel.compose)
                implementation(libs.androidx.navigation.compose)
                implementation(libs.kotlinx.serialization.core)
                implementation(libs.kotlinx.serialization.json)
                implementation(libs.kotlinx.datetime)
                implementation(libs.multiplatform.settings)
                implementation(libs.markdown.renderer)
                implementation(libs.markdown.renderer.m3)
                implementation(libs.highlights)
                implementation(libs.connect.kotlin)
                implementation(libs.connect.kotlin.okhttp)
                implementation(libs.connect.kotlin.javalite.ext)
                implementation(libs.okhttp)
                implementation(libs.protobuf.javalite)
                implementation(libs.protobuf.kotlin.lite)
                implementation(libs.kotlinx.coroutines.android)
                implementation(project.dependencies.variantOf(libs.jna) { artifactType("aar") })
                runtimeOnly(libs.rustls.platform.verifier)
            }
        }
        commonMain {
            dependencies {
                implementation(libs.compose.runtime)
                implementation(libs.compose.components.resources)
            }
        }
        getByName("androidHostTest").dependencies {
            implementation(libs.kotlin.test)
            implementation(libs.kotlinx.coroutines.test)
            implementation(libs.multiplatform.settings.test)
            implementation(libs.jna)
            implementation(libs.okhttp.mockwebserver)
            implementation(libs.robolectric)
            implementation(libs.compose.uiTestJunit4)
            implementation(libs.androidx.compose.uiTestManifest)
            implementation(libs.androidx.test.espresso.core)
        }
    }
}

dependencies {
    detektPlugins(libs.compose.rules.detekt)
}

detekt {
    buildUponDefaultConfig = true
    config.setFrom(rootProject.file("mobile/detekt.yml"))
}

composeCompiler {
    stabilityConfigurationFiles.add(layout.projectDirectory.file("compose-stability.conf"))
}

tasks
    .withType<dev.detekt.gradle.Detekt>()
    .named { it == "detektMainAndroid" }
    .configureEach {
        libraries.from(
            tasks.named<JavaCompile>("compileAndroidMainJavaWithJavac").flatMap {
                it.destinationDirectory
            }
        )
    }

androidComponents {
    onVariants {
        it.sources.java?.addGeneratedSourceDirectory(generateProtoBindings, BufGenerate::outputDir)
    }
}

val allAndroidAbis = listOf("arm64-v8a", "armeabi-v7a", "x86", "x86_64")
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
val lemmaHostLibPath =
    "target/debug/" +
        when {
            org.gradle.internal.os.OperatingSystem.current().isWindows -> "lemma_uniffi.dll"
            org.gradle.internal.os.OperatingSystem.current().isMacOsX -> "liblemma_uniffi.dylib"
            else -> "liblemma_uniffi.so"
        }
val androidSdkDir =
    System.getenv("ANDROID_HOME")
        ?: rootProject
            .file("local.properties")
            .takeIf { it.isFile }
            ?.let { localProps ->
                val props = Properties()
                localProps.inputStream().use { stream -> props.load(stream) }
                props.getProperty("sdk.dir")
            }
val androidNdkDir = androidSdkDir?.let { sdk ->
    file("${sdk}/ndk").listFiles()?.filter { it.isDirectory }?.maxByOrNull { it.name }
}

val uniffiGeneratedDir = layout.buildDirectory.dir("generated/source/uniffi")
val lemmaJniLibsDir = layout.projectDirectory.dir("src/androidMain/jniLibs")
val lemmaRustCrates =
    listOf("lemma-proto", "lemma-core", "lemma-store", "lemma-exec", "lemma-engine", "lemma-uniffi")

fun Task.registerLemmaRustInputs() {
    inputs.file(rootProject.file("Cargo.toml"))
    inputs.file(rootProject.file("Cargo.lock"))
    inputs.dir(rootProject.file("proto/lemma"))
    inputs.dir(rootProject.file("crates/lemma-store/presets"))
    lemmaRustCrates.forEach { crate ->
        inputs.dir(rootProject.file("crates/$crate/src"))
        inputs.file(rootProject.file("crates/$crate/Cargo.toml"))
        rootProject.file("crates/$crate/build.rs").takeIf(File::isFile)?.let(inputs::file)
    }
}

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
    jvmArgs(
        "--add-opens=java.base/jdk.internal.access=ALL-UNNAMED",
        "--add-opens=java.base/jdk.internal.ref=ALL-UNNAMED",
    )
    listOf("lemma_core", "lemma_uniffi").forEach { component ->
        systemProperty(
            "uniffi.component.$component.libraryOverride",
            rootProject.file(lemmaHostLibPath).absolutePath,
        )
    }
}

val generateUniffiBindings =
    tasks.register<Exec>("generateUniffiBindings") {
        dependsOn(buildLemmaUniffiHost)
        workingDir = rootProject.projectDir
        commandLine(
            "cargo",
            "run",
            "-p",
            "lemma-uniffi",
            "--features",
            "bindgen",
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
        inputs.file(rootProject.file("crates/lemma-uniffi/uniffi.toml"))
        inputs.file(rootProject.file(lemmaHostLibPath))
        outputs.dir(uniffiGeneratedDir)
        val outputDir = uniffiGeneratedDir.get().asFile
        doFirst { outputDir.deleteRecursively() }
    }

val buildLemmaUniffiJniLibs =
    tasks.register<Exec>("buildLemmaUniffiJniLibs") {
        workingDir = rootProject.projectDir
        androidNdkDir?.let { environment("ANDROID_NDK_HOME", it.absolutePath) }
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
        registerLemmaRustInputs()
        outputs.dir(lemmaJniLibsDir)
        val outputDir = lemmaJniLibsDir.asFile
        doFirst { outputDir.deleteRecursively() }
    }

tasks.configureEach {
    if (name.startsWith("compileAndroid")) {
        dependsOn(generateUniffiBindings)
    }
    if (
        listOf("ComposeResources", "ValueResources", "ResourceAccessors", "ResourceCollectors")
            .any { it in name }
    ) {
        dependsOn(generateStrings)
    }
    if (name.startsWith("merge") && name.endsWith("JniLibFolders")) {
        dependsOn(buildLemmaUniffiJniLibs)
    }
}
