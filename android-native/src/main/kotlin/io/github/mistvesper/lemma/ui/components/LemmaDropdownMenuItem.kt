package io.github.mistvesper.lemma.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.size
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.LemmaTheme

@Composable
fun LemmaDropdownMenuItem(
    title: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    @DrawableRes icon: Int? = null,
    destructive: Boolean = false,
) {
    LemmaDropdownMenuItem(AnnotatedString(title), onClick, modifier, icon, destructive)
}

@Composable
fun LemmaDropdownMenuItem(
    title: AnnotatedString,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    @DrawableRes icon: Int? = null,
    destructive: Boolean = false,
) {
    val color = if (destructive) LemmaTheme.colors.danger else LemmaTheme.colors.text
    DropdownMenuItem(
        text = {
            Text(
                text = title,
                style = LemmaTheme.typography.body,
                color = color,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        },
        leadingIcon =
            icon?.let {
                {
                    Icon(
                        painter = painterResource(it),
                        contentDescription = null,
                        tint = color,
                        modifier = Modifier.size(20.dp),
                    )
                }
            },
        onClick = onClick,
        modifier = modifier,
    )
}
