import java.awt.Font;
import java.awt.font.FontRenderContext;
import java.awt.font.TextLayout;
import java.io.PrintWriter;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;

import com.easyuml.classdiagram.FontTextMeasurer;

/**
 * P0 기준 자료: 원본 JRE의 SansSerif 실제 글꼴과 글자 측정 표.
 * 실행: java --add-exports java.desktop/sun.font=ALL-UNNAMED -cp <classpath> FontProbe <out-dir>
 */
public class FontProbe {
	static final FontRenderContext FRC = new FontRenderContext(null, true, true);
	static final String[] SAMPLES = {
		"Hy", "Animal", "+String name", "-int age", "+eat(food) void", "*Animal*", "/abstract()/", "_static_",
		"<<interface>>", "\\<<escaped\\>>", "Owner", "List<List<int>>", "Agjpqy 0123", "W", "i", " ",
		"한글", "고양이", "사용자 로그인", "오리", "매 초", "성공", "a한b글c", "«actor»", "ping", "error",
		"loop [매 초]", "alt [성공]", "Serializable", "uses", "owns", "1", "*", "0..*",
	};
	static final int[] SIZES = { 10, 12, 14, 16, 18, 20, 24, 28, 32 };

	public static void main(String[] args) throws Exception {
		Path out = Paths.get(args[0]);
		Files.createDirectories(out);
		try (PrintWriter w = new PrintWriter(Files.newBufferedWriter(out.resolve("fonts.txt"), StandardCharsets.UTF_8))) {
			w.println("java.version=" + System.getProperty("java.version"));
			w.println("os=" + System.getProperty("os.name") + " " + System.getProperty("os.version"));
			for (int style : new int[] { Font.PLAIN, Font.BOLD, Font.ITALIC }) {
				Font f = new Font(Font.SANS_SERIF, style, 14);
				w.println("== SansSerif style=" + style + " fontName=" + f.getFontName() + " psName=" + f.getPSName());
				describeComposite(f, w);
			}
		}
		FontTextMeasurer gen = new FontTextMeasurer();
		try (PrintWriter w = new PrintWriter(Files.newBufferedWriter(out.resolve("measure.tsv"), StandardCharsets.UTF_8))) {
			w.println("kind\tsize\tstyle\ttext\tadvance\tvisibleAdvance\tascent\tdescent\tinkHeight");
			w.println("generator\t14\t-\t(lineHeight)\t" + gen.lineHeight() + "\t\t\t\t");
			for (String s : SAMPLES) {
				w.println("generator\t14\t-\t" + s + "\t" + gen.width(s) + "\t\t\t\t");
			}
			for (int size : SIZES) {
				for (int style : new int[] { Font.PLAIN, Font.BOLD, Font.ITALIC }) {
					Font f = new Font(Font.SANS_SERIF, style, size);
					for (String s : SAMPLES) {
						if (s.trim().isEmpty()) {
							continue;
						}
						TextLayout t = new TextLayout(s, f, FRC);
						w.println("layout\t" + size + "\t" + style + "\t" + s + "\t" + t.getAdvance() + "\t" + t.getVisibleAdvance()
								+ "\t" + t.getAscent() + "\t" + t.getDescent() + "\t" + t.getBounds().getHeight());
					}
				}
			}
		}
	}

	/** sun.font 내부 API로 논리 글꼴의 실제 글꼴 목록을 적는다. 실패하면 이유만 적는다. */
	static void describeComposite(Font f, PrintWriter w) {
		try {
			Class<?> util = Class.forName("sun.font.FontUtilities");
			Object font2d = util.getMethod("getFont2D", Font.class).invoke(null, f);
			w.println("  font2D=" + font2d.getClass().getName());
			Class<?> composite = Class.forName("sun.font.CompositeFont");
			if (composite.isInstance(font2d)) {
				int n = (int) composite.getMethod("getNumSlots").invoke(font2d);
				Method slot = composite.getMethod("getSlotFont", int.class);
				for (int i = 0; i < n; i++) {
					Object pf = slot.invoke(font2d, i);
					Object name = pf.getClass().getMethod("getFontName", java.util.Locale.class).invoke(pf, (Object) null);
					String file = "";
					try {
						java.lang.reflect.Field fld = Class.forName("sun.font.FileFont").getDeclaredField("platName");
						fld.setAccessible(true);
						file = String.valueOf(fld.get(pf));
					} catch (Exception ignored) {
						// 파일 경로는 선택 정보
					}
					w.println("  slot[" + i + "] " + name + " " + file);
				}
			}
		} catch (Exception e) {
			w.println("  (composite 조회 실패: " + e + ")");
		}
	}
}
