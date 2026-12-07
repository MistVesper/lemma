import { git } from "../shared/repository.ts";
import { selectChecks } from "./check-plan.ts";

const args = process.argv.slice(2);
const baseRef = args[0] ?? "origin/main...HEAD";
const changed = git(["diff", "--name-only", baseRef])
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);

const { recipes, consentRequired } = selectChecks(changed);
if (recipes.length === 0) {
    console.log("No checks selected.");
} else {
    for (const recipe of recipes) {
        const tag = consentRequired.includes(recipe)
            ? " [requires compile consent]"
            : "";
        console.log(`just ${recipe}${tag}`);
    }
}
