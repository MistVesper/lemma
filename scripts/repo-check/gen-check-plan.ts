import { git } from "../shared/repository.ts";
import { selectChecks } from "./check-plan.ts";

const args = process.argv.slice(2);
const baseRef = args[0] ?? "origin/main...HEAD";
const changed = git(["diff", "--name-only", baseRef])
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);

const { commands, consentRequired } = selectChecks(changed);
if (commands.length === 0) {
    console.log("No checks selected.");
} else {
    for (const command of commands) {
        const tag = consentRequired.includes(command)
            ? " [requires compile consent]"
            : "";
        console.log(`${command}${tag}`);
    }
}
