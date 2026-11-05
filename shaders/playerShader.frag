#version 100
precision lowp float;

varying vec2 fragTexCoord;
varying vec4 fragColor;

uniform sampler2D texture0;
uniform vec4 colDiffuse;

uniform vec4 original_0;
uniform vec4 original_1;

uniform vec4 replace_0;
uniform vec4 replace_1;

void main() {
	vec4 tex = texture2D(texture0, fragTexCoord);
	vec4 color;

	if (distance(tex, original_0) <= 0.01) {
		color = replace_0;
	} else if (distance(tex, original_1) <= 0.01) {
		color = replace_1;
	} else {
		color = tex;
	}

	gl_FragColor = color * colDiffuse * fragColor;
}
