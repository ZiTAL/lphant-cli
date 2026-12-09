using System;
using System.Collections;
using System.ComponentModel;
using System.Diagnostics;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;
using eLePhant.Client.Properties;

public class fb : Form
{
	public struct b
	{
		public float a;

		public float b;

		public b(float A_0, float A_1)
		{
			a = A_1;
			b = A_0;
		}
	}

	public delegate void a(string A_0);

	public const string a = "Version 3.51";

	private const int m_b = 17;

	private const int m_c = 0;

	public static ArrayList d;

	private IContainer m_e;

	private aa m_f;

	private b5 m_g;

	private d7 m_h;

	private mp m_i;

	private fc m_j;

	private kf m_k;

	public i3 l;

	private ef m_m;

	private ToolTip m_n;

	private Form m_o;

	private bool m_p;

	private string m_q;

	internal static h0 r;

	private NotifyIcon m_s;

	private ImageList m_t;

	private q m_u;

	private ff m_v;

	private Mutex m_w;

	private Icon m_x;

	private FormWindowState m_y;

	private string z;

	public static global::a aa;

	public static byte ab;

	public static d5 ac;

	internal static ah ad;

	private Graphics ae;

	private ContextMenuStrip af;

	private ToolStripMenuItem ag;

	private ToolStripMenuItem ah;

	private ToolStripMenuItem ai;

	private ToolStripMenuItem aj;

	private ToolStripMenuItem ak;

	private byte al;

	public bool am = true;

	private ToolStripSeparator an;

	private ToolStripSeparator ao;

	private ToolStripContainer ap;

	private StatusStrip aq;

	private ToolStripStatusLabel ar;

	private ToolStripDropDownButton @as;

	private ToolStripMenuItem at;

	private ToolStripMenuItem au;

	private ToolStripStatusLabel av;

	private ToolStripDropDownButton aw;

	private ToolStripMenuItem ax;

	private ToolStripMenuItem ay;

	private ToolStripStatusLabel az;

	private ToolStripDropDownButton a0;

	private ToolStripStatusLabel a1;

	private ToolStripMenuItem a2;

	private ToolStripMenuItem a3;

	private ToolStripStatusLabel a4;

	private ToolStrip a5;

	private ToolStripButton a6;

	private ToolStripButton a7;

	private ToolStripButton a8;

	private ToolStripButton a9;

	private ToolStripButton ba;

	private ToolStripButton bb;

	private ToolStripSeparator bc;

	private ToolStripButton bd;

	private ToolStripSplitButton be;

	private ch bf;

	private int bg;

	public ImageList bh;

	private ToolStripSeparator bi;

	private ToolStripMenuItem bj;

	private ToolStripStatusLabel bk;

	private ToolStripMenuItem bl;

	private ToolStripMenuItem bm;

	private int bn;

	[SpecialName]
	public h0 o()
	{
		return fb.r;
	}

	[STAThread]
	private static void a(string[] A_0)
	{
		new ia(A_0);
	}

	public fb(string A_0, Mutex A_1)
	{
		this.m_w = A_1;
		this.m_q = A_0;
		this.m_v = null;
		Console.WriteLine("Startup: initializing preferences");
		n();
		Console.WriteLine("Startup: initializing components");
		k();
		Console.WriteLine("Startup: initializing app");
		m();
	}

	public fb(string A_0, Mutex A_1, ff A_2)
	{
		this.m_w = A_1;
		this.m_q = A_0;
		this.m_v = A_2;
		n();
		k();
		m();
	}

	private void n()
	{
		ad = new ah("", "configInterface.xml", "0.01", "lphantInterface");
		ad.b((ah.a)a);
		ad.a((ah.b)a);
		ad.b();
	}

	protected override void a(ref Message A_0)
	{
		if (((Message)(ref A_0)).Msg == 74)
		{
			d1.k k10 = (d1.k)((Message)(ref A_0)).GetLParam(default(d1.k).GetType());
			byte[] array = new byte[k10.b];
			IntPtr source = k10.c;
			Marshal.Copy(source, array, 0, k10.b);
			string text = Encoding.Default.GetString(array);
			if (text != null && text != "" && this.m_f != null)
			{
				a(text);
			}
			if (this.m_s != null && !this.m_s.Visible)
			{
				((Form)this).Activate();
			}
		}
		((Form)this).WndProc(ref A_0);
	}

	private void m()
	{
		//IL_001a: Unknown result type (might be due to invalid IL or missing references)
		//IL_00a4: Unknown result type (might be due to invalid IL or missing references)
		bg = -1;
		bn = -1;
		Console.WriteLine("Startup: setting window state");
		this.m_y = (FormWindowState)0;
		Console.WriteLine("Startup: creating icons list");
		ac = new d5();
		Console.WriteLine("Startup: creating skins handler");
		al = 10;
		Console.WriteLine("Startup: creating globalization");
		aa = new global::a(Application.StartupPath + Path.DirectorySeparatorChar + "language", "interface_", "xml", ad.b("Language"));
		if (!aa.b())
		{
			MessageBox.Show("Lphant language files not found. Please reinstall Lphant", "Lphant", (MessageBoxButtons)0, (MessageBoxIcon)16);
		}
		Console.WriteLine("Startup: globalizing");
		c();
		this.m_p = false;
		Console.WriteLine("Startup: setting notifier taskbar");
		this.m_u = new q();
		this.m_u.af = new Rectangle(50, 65, 100, 70);
		this.m_u.ag = new Rectangle(8, 75, 133, 100);
		this.m_u.d(Color.White);
		this.m_u.c((EventHandler)n);
		Console.WriteLine("Startup: set sking");
		Console.WriteLine("Startup: apply skin");
		dm.a().a(ad.a("Skin2", "Tan"));
		a();
		bf.a(ad.a("AutoGraphicScale", A_1: false));
		bf.a(ad.a("GraphicScale", 1));
		Console.WriteLine("Startup: creating FDownloads ");
		this.m_g = new b5(this);
		((Form)this.m_g).TopLevel = false;
		((Control)ap.ContentPanel).Controls.Add((Control)(object)this.m_g);
		((Control)this.m_g).Dock = (DockStyle)5;
		this.m_g.j();
		Console.WriteLine("Startup: creating FUploads ");
		this.m_h = new d7(this);
		((Form)this.m_h).TopLevel = false;
		((Control)this.m_h).Dock = (DockStyle)5;
		((Control)ap.ContentPanel).Controls.Add((Control)(object)this.m_h);
		((Control)this.m_h).Dock = (DockStyle)5;
		this.m_h.d();
		Console.WriteLine("Startup: creating FServers ");
		this.m_i = new mp();
		((Form)this.m_i).TopLevel = false;
		((Control)this.m_i).Dock = (DockStyle)5;
		((Control)ap.ContentPanel).Controls.Add((Control)(object)this.m_i);
		((Control)this.m_i).Dock = (DockStyle)5;
		this.m_i.d = ar;
		this.m_i.c();
		Console.WriteLine("Startup: creating FSearch ");
		this.m_j = new fc();
		((Form)this.m_j).TopLevel = false;
		((Control)this.m_j).Dock = (DockStyle)5;
		((Control)ap.ContentPanel).Controls.Add((Control)(object)this.m_j);
		((Control)this.m_j).Dock = (DockStyle)5;
		this.m_j.e();
		Console.WriteLine("Startup: creating FFriends ");
		this.l = new i3();
		((Form)this.l).TopLevel = false;
		((Control)this.l).Dock = (DockStyle)5;
		((Control)ap.ContentPanel).Controls.Add((Control)(object)this.l);
		((Control)this.l).Dock = (DockStyle)5;
		this.l.f();
		Console.WriteLine("Startup: creating FStats ");
		this.m_k = new kf();
		((Form)this.m_k).TopLevel = false;
		((Control)this.m_k).Dock = (DockStyle)5;
		((Control)ap.ContentPanel).Controls.Add((Control)(object)this.m_k);
		((Control)this.m_k).Dock = (DockStyle)5;
		this.m_g.b(a);
		Console.WriteLine("Startup: assign elinks ");
		if (ad.a("TakeElinks", A_1: true))
		{
			try
			{
				ms.i();
			}
			catch
			{
			}
		}
		if (ad.a("TakeTorrents", A_1: true))
		{
			try
			{
				ms.h();
			}
			catch
			{
			}
		}
		this.m_m = null;
		Console.WriteLine("Startup: end Load");
	}

	internal void a(object A_0, m A_1)
	{
		switch (A_1.a())
		{
		case "MinimizeToTray":
			A_1.a(true);
			break;
		case "TaskBarNotifier":
			A_1.a(true);
			break;
		case "PreviewPlayer":
			A_1.a("");
			break;
		case "StartupConnectionSelect":
			A_1.a(false);
			break;
		case "Language":
			A_1.a(CultureInfo.CurrentCulture.Name);
			break;
		case "eLinkFromBrowserStopped":
			A_1.a(false);
			break;
		case "OnMessageSwitchToFriendForm":
			A_1.a(true);
			break;
		case "FilterShowCount":
			A_1.a(true);
			break;
		case "FilterShowTotalSizes":
			A_1.a(true);
			break;
		case "AutoSort":
			A_1.a(false);
			break;
		}
	}

	private void l()
	{
		this.m_i.a(this.m_f);
		this.m_g.a(this.m_f);
		this.m_h.a(this.m_f);
		this.m_j.a(this.m_f);
		this.l.a(this.m_f);
		this.m_k.b(this.m_f);
		fb.r = this.m_f.o();
		bf.a(0f);
		if (fb.r.h > fb.r.g)
		{
			bf.b((float)(int)fb.r.h);
		}
		else
		{
			bf.b((float)(int)fb.r.g);
		}
		this.m_o = (Form)(object)this.m_g;
		this.m_f.m(b);
		this.m_f.b((cd)a);
		this.m_f.a((hq)c);
		this.m_f.e((hq)b);
		this.m_f.b((hq)a);
	}

	protected override void b(bool A_0)
	{
		try
		{
			if (A_0 && this.m_e != null)
			{
				this.m_e.Dispose();
			}
			((Form)this).Dispose(A_0);
		}
		catch (Exception ex2)
		{
			Console.WriteLine(ex2.ToString());
		}
	}

	private void k()
	{
		//IL_0022: Unknown result type (might be due to invalid IL or missing references)
		//IL_002c: Expected O, but got Unknown
		//IL_0033: Unknown result type (might be due to invalid IL or missing references)
		//IL_003d: Expected O, but got Unknown
		//IL_0044: Unknown result type (might be due to invalid IL or missing references)
		//IL_004e: Expected O, but got Unknown
		//IL_004f: Unknown result type (might be due to invalid IL or missing references)
		//IL_0059: Expected O, but got Unknown
		//IL_005a: Unknown result type (might be due to invalid IL or missing references)
		//IL_0064: Expected O, but got Unknown
		//IL_0065: Unknown result type (might be due to invalid IL or missing references)
		//IL_006f: Expected O, but got Unknown
		//IL_0070: Unknown result type (might be due to invalid IL or missing references)
		//IL_007a: Expected O, but got Unknown
		//IL_007b: Unknown result type (might be due to invalid IL or missing references)
		//IL_0085: Expected O, but got Unknown
		//IL_0086: Unknown result type (might be due to invalid IL or missing references)
		//IL_0090: Expected O, but got Unknown
		//IL_0091: Unknown result type (might be due to invalid IL or missing references)
		//IL_009b: Expected O, but got Unknown
		//IL_009c: Unknown result type (might be due to invalid IL or missing references)
		//IL_00a6: Expected O, but got Unknown
		//IL_00a7: Unknown result type (might be due to invalid IL or missing references)
		//IL_00b1: Expected O, but got Unknown
		//IL_00b8: Unknown result type (might be due to invalid IL or missing references)
		//IL_00c2: Expected O, but got Unknown
		//IL_00c3: Unknown result type (might be due to invalid IL or missing references)
		//IL_00cd: Expected O, but got Unknown
		//IL_00ce: Unknown result type (might be due to invalid IL or missing references)
		//IL_00d8: Expected O, but got Unknown
		//IL_00d9: Unknown result type (might be due to invalid IL or missing references)
		//IL_00e3: Expected O, but got Unknown
		//IL_00e4: Unknown result type (might be due to invalid IL or missing references)
		//IL_00ee: Expected O, but got Unknown
		//IL_00ef: Unknown result type (might be due to invalid IL or missing references)
		//IL_00f9: Expected O, but got Unknown
		//IL_00fa: Unknown result type (might be due to invalid IL or missing references)
		//IL_0104: Expected O, but got Unknown
		//IL_0105: Unknown result type (might be due to invalid IL or missing references)
		//IL_010f: Expected O, but got Unknown
		//IL_0110: Unknown result type (might be due to invalid IL or missing references)
		//IL_011a: Expected O, but got Unknown
		//IL_011b: Unknown result type (might be due to invalid IL or missing references)
		//IL_0125: Expected O, but got Unknown
		//IL_0126: Unknown result type (might be due to invalid IL or missing references)
		//IL_0130: Expected O, but got Unknown
		//IL_0131: Unknown result type (might be due to invalid IL or missing references)
		//IL_013b: Expected O, but got Unknown
		//IL_013c: Unknown result type (might be due to invalid IL or missing references)
		//IL_0146: Expected O, but got Unknown
		//IL_0147: Unknown result type (might be due to invalid IL or missing references)
		//IL_0151: Expected O, but got Unknown
		//IL_0152: Unknown result type (might be due to invalid IL or missing references)
		//IL_015c: Expected O, but got Unknown
		//IL_015d: Unknown result type (might be due to invalid IL or missing references)
		//IL_0167: Expected O, but got Unknown
		//IL_0168: Unknown result type (might be due to invalid IL or missing references)
		//IL_0172: Expected O, but got Unknown
		//IL_0173: Unknown result type (might be due to invalid IL or missing references)
		//IL_017d: Expected O, but got Unknown
		//IL_017e: Unknown result type (might be due to invalid IL or missing references)
		//IL_0188: Expected O, but got Unknown
		//IL_0189: Unknown result type (might be due to invalid IL or missing references)
		//IL_0193: Expected O, but got Unknown
		//IL_0194: Unknown result type (might be due to invalid IL or missing references)
		//IL_019e: Expected O, but got Unknown
		//IL_019f: Unknown result type (might be due to invalid IL or missing references)
		//IL_01a9: Expected O, but got Unknown
		//IL_01aa: Unknown result type (might be due to invalid IL or missing references)
		//IL_01b4: Expected O, but got Unknown
		//IL_01b5: Unknown result type (might be due to invalid IL or missing references)
		//IL_01bf: Expected O, but got Unknown
		//IL_01c0: Unknown result type (might be due to invalid IL or missing references)
		//IL_01ca: Expected O, but got Unknown
		//IL_01cb: Unknown result type (might be due to invalid IL or missing references)
		//IL_01d5: Expected O, but got Unknown
		//IL_01d6: Unknown result type (might be due to invalid IL or missing references)
		//IL_01e0: Expected O, but got Unknown
		//IL_01e1: Unknown result type (might be due to invalid IL or missing references)
		//IL_01eb: Expected O, but got Unknown
		//IL_01ec: Unknown result type (might be due to invalid IL or missing references)
		//IL_01f6: Expected O, but got Unknown
		//IL_01f7: Unknown result type (might be due to invalid IL or missing references)
		//IL_0201: Expected O, but got Unknown
		//IL_0208: Unknown result type (might be due to invalid IL or missing references)
		//IL_0212: Expected O, but got Unknown
		//IL_02a2: Unknown result type (might be due to invalid IL or missing references)
		//IL_02ac: Expected O, but got Unknown
		//IL_05fe: Unknown result type (might be due to invalid IL or missing references)
		//IL_0608: Expected O, but got Unknown
		//IL_0fee: Unknown result type (might be due to invalid IL or missing references)
		//IL_1604: Unknown result type (might be due to invalid IL or missing references)
		//IL_160e: Expected O, but got Unknown
		//IL_17ec: Unknown result type (might be due to invalid IL or missing references)
		//IL_17f6: Expected O, but got Unknown
		//IL_183b: Unknown result type (might be due to invalid IL or missing references)
		//IL_1845: Expected O, but got Unknown
		//IL_185f: Unknown result type (might be due to invalid IL or missing references)
		//IL_1869: Expected O, but got Unknown
		this.m_e = new Container();
		ComponentResourceManager componentResourceManager = new ComponentResourceManager(typeof(fb));
		this.m_n = new ToolTip(this.m_e);
		this.m_s = new NotifyIcon(this.m_e);
		af = new ContextMenuStrip(this.m_e);
		ag = new ToolStripMenuItem();
		ah = new ToolStripMenuItem();
		ai = new ToolStripMenuItem();
		bi = new ToolStripSeparator();
		bj = new ToolStripMenuItem();
		an = new ToolStripSeparator();
		ak = new ToolStripMenuItem();
		ao = new ToolStripSeparator();
		aj = new ToolStripMenuItem();
		this.m_t = new ImageList(this.m_e);
		ap = new ToolStripContainer();
		aq = new StatusStrip();
		ar = new ToolStripStatusLabel();
		@as = new ToolStripDropDownButton();
		at = new ToolStripMenuItem();
		au = new ToolStripMenuItem();
		av = new ToolStripStatusLabel();
		aw = new ToolStripDropDownButton();
		ax = new ToolStripMenuItem();
		ay = new ToolStripMenuItem();
		az = new ToolStripStatusLabel();
		a0 = new ToolStripDropDownButton();
		a2 = new ToolStripMenuItem();
		a3 = new ToolStripMenuItem();
		a1 = new ToolStripStatusLabel();
		a4 = new ToolStripStatusLabel();
		bk = new ToolStripStatusLabel();
		a5 = new ToolStrip();
		a6 = new ToolStripButton();
		a7 = new ToolStripButton();
		a8 = new ToolStripButton();
		a9 = new ToolStripButton();
		ba = new ToolStripButton();
		bb = new ToolStripButton();
		bc = new ToolStripSeparator();
		bd = new ToolStripButton();
		be = new ToolStripSplitButton();
		bl = new ToolStripMenuItem();
		bm = new ToolStripMenuItem();
		bh = new ImageList(this.m_e);
		bf = new ch(this.m_e);
		((Control)af).SuspendLayout();
		((Control)ap.BottomToolStripPanel).SuspendLayout();
		((Control)ap.TopToolStripPanel).SuspendLayout();
		((Control)ap).SuspendLayout();
		((Control)aq).SuspendLayout();
		((Control)a5).SuspendLayout();
		((ISupportInitialize)bf).BeginInit();
		((Control)this).SuspendLayout();
		this.m_s.ContextMenuStrip = af;
		this.m_s.Icon = (Icon)componentResourceManager.GetObject("notifyIcon1.Icon");
		this.m_s.Text = "lphant";
		this.m_s.DoubleClick += t;
		((ToolStrip)af).Items.AddRange((ToolStripItem[])(object)new ToolStripItem[9]
		{
			(ToolStripItem)ag,
			(ToolStripItem)ah,
			(ToolStripItem)ai,
			(ToolStripItem)bi,
			(ToolStripItem)bj,
			(ToolStripItem)an,
			(ToolStripItem)ak,
			(ToolStripItem)ao,
			(ToolStripItem)aj
		});
		((Control)af).Name = "contextMenuNotifyIcon";
		((Control)af).Size = new Size(216, 154);
		((ToolStripDropDown)af).Opened += r;
		((ToolStripItem)ag).Image = (Image)(object)Resources.WindowRestore;
		((ToolStripItem)ag).Name = "menuItemNotifyIconOpen";
		((ToolStripItem)ag).Size = new Size(215, 22);
		((ToolStripItem)ag).Text = "Open";
		((ToolStripItem)ag).Click += t;
		((ToolStripItem)ah).Image = (Image)(object)Resources.closeNormal;
		((ToolStripItem)ah).Name = "menuItemNotifyIconQuit";
		((ToolStripItem)ah).Size = new Size(215, 22);
		((ToolStripItem)ah).Text = "Quit";
		((ToolStripItem)ah).Click += l;
		((ToolStripItem)ai).Image = (Image)(object)Resources.Config16x16;
		((ToolStripItem)ai).Name = "menuItemNotifyIconOptions";
		((ToolStripItem)ai).Size = new Size(215, 22);
		((ToolStripItem)ai).Text = "Options";
		((ToolStripItem)ai).Click += k;
		((ToolStripItem)bi).Name = "toolStripMenuItem1";
		((ToolStripItem)bi).Size = new Size(212, 6);
		((ToolStripItem)bj).Image = (Image)(object)Resources.xp_lphant_XP;
		((ToolStripItem)bj).Name = "ToolStripMenuItemOpenIncoming";
		((ToolStripItem)bj).Size = new Size(215, 22);
		((ToolStripItem)bj).Text = "Abrir carpeta de descargas";
		((ToolStripItem)bj).Click += d;
		((ToolStripItem)an).Name = "menuItem1";
		((ToolStripItem)an).Size = new Size(212, 6);
		((ToolStripItem)ak).Name = "menuItemNotifyIconConection";
		((ToolStripItem)ak).Size = new Size(215, 22);
		((ToolStripItem)ak).Text = "Conection";
		((ToolStripItem)ao).Name = "menuItem2";
		((ToolStripItem)ao).Size = new Size(212, 6);
		((ToolStripItem)aj).Name = "menuItemNotifyIconMiniLphant";
		((ToolStripItem)aj).Size = new Size(215, 22);
		((ToolStripItem)aj).Text = "Mini Lphant";
		((ToolStripItem)aj).Click += j;
		this.m_t.ImageStream = (ImageListStreamer)componentResourceManager.GetObject("imageListIcons.ImageStream");
		this.m_t.TransparentColor = Color.Transparent;
		this.m_t.Images.SetKeyName(0, "");
		this.m_t.Images.SetKeyName(1, "");
		this.m_t.Images.SetKeyName(2, "");
		this.m_t.Images.SetKeyName(3, "");
		((Control)ap.BottomToolStripPanel).Controls.Add((Control)(object)aq);
		ap.ContentPanel.RenderMode = (ToolStripRenderMode)3;
		((Control)ap.ContentPanel).Size = new Size(787, 484);
		((Control)ap).Dock = (DockStyle)5;
		((Control)ap).Location = new Point(0, 0);
		((Control)ap).Name = "toolStripContainer1";
		((Control)ap).Size = new Size(787, 561);
		((Control)ap).TabIndex = 21;
		((Control)ap).Text = "toolStripContainer1";
		((Control)ap.TopToolStripPanel).Controls.Add((Control)(object)a5);
		((Control)aq).AutoSize = false;
		((Control)aq).Dock = (DockStyle)0;
		((ToolStrip)aq).Items.AddRange((ToolStripItem[])(object)new ToolStripItem[9]
		{
			(ToolStripItem)ar,
			(ToolStripItem)@as,
			(ToolStripItem)av,
			(ToolStripItem)aw,
			(ToolStripItem)az,
			(ToolStripItem)a0,
			(ToolStripItem)a1,
			(ToolStripItem)a4,
			(ToolStripItem)bk
		});
		((Control)aq).Location = new Point(0, 0);
		((Control)aq).Name = "statusStrip1";
		((ToolStrip)aq).RenderMode = (ToolStripRenderMode)3;
		aq.ShowItemToolTips = true;
		((Control)aq).Size = new Size(787, 22);
		((Control)aq).TabIndex = 1;
		((ToolStrip)aq).TabStop = true;
		((ToolStripItem)ar).AutoSize = false;
		ar.BorderSides = (ToolStripStatusLabelBorderSides)4;
		((ToolStripItem)ar).Name = "toolStripStatusLabelLog";
		((ToolStripItem)ar).Size = new Size(380, 17);
		ar.Spring = true;
		((ToolStripItem)ar).Text = "Lphant";
		((ToolStripItem)ar).TextAlign = (ContentAlignment)16;
		((ToolStripItem)ar).TextChanged += o;
		@as.AutoToolTip = false;
		((ToolStripItem)@as).DisplayStyle = (ToolStripItemDisplayStyle)2;
		((ToolStripDropDownItem)@as).DropDownItems.AddRange((ToolStripItem[])(object)new ToolStripItem[2]
		{
			(ToolStripItem)at,
			(ToolStripItem)au
		});
		((ToolStripItem)@as).Image = (Image)(object)Resources.up;
		((ToolStripItem)@as).ImageTransparentColor = Color.Magenta;
		((ToolStripItem)@as).Name = "toolStripDropDownButtonUP";
		((ToolStripItem)@as).Size = new Size(29, 20);
		((ToolStripItem)@as).Text = "toolStripDropDownButton1";
		((ToolStripDropDownItem)@as).DropDownOpening += g;
		((ToolStripItem)at).Image = (Image)(object)Resources.bittorrent;
		((ToolStripItem)at).Name = "ToolStripMenuItemUPBT";
		((ToolStripItem)at).Size = new Size(108, 22);
		((ToolStripItem)at).Text = "BT:";
		((ToolStripItem)at).Click += f;
		((ToolStripItem)au).Image = (Image)(object)Resources.edonkey;
		((ToolStripItem)au).Name = "ToolStripMenuItemUPEDK";
		((ToolStripItem)au).Size = new Size(108, 22);
		((ToolStripItem)au).Text = "EDK:";
		((ToolStripItem)au).Click += f;
		((ToolStripItem)av).AutoSize = false;
		av.BorderSides = (ToolStripStatusLabelBorderSides)4;
		((ToolStripItem)av).Name = "toolStripStatusLabelUP";
		((ToolStripItem)av).Size = new Size(47, 17);
		((ToolStripItem)av).Text = "999.999";
		((ToolStripItem)av).TextAlign = (ContentAlignment)16;
		aw.AutoToolTip = false;
		((ToolStripItem)aw).DisplayStyle = (ToolStripItemDisplayStyle)2;
		((ToolStripDropDownItem)aw).DropDownItems.AddRange((ToolStripItem[])(object)new ToolStripItem[2]
		{
			(ToolStripItem)ax,
			(ToolStripItem)ay
		});
		((ToolStripItem)aw).Image = (Image)(object)Resources.down;
		((ToolStripItem)aw).ImageTransparentColor = Color.Magenta;
		((ToolStripItem)aw).Name = "toolStripDropDownButtonDO";
		((ToolStripItem)aw).Size = new Size(29, 20);
		((ToolStripItem)aw).Text = "toolStripDropDownButton2";
		((ToolStripDropDownItem)aw).DropDownOpening += g;
		((ToolStripItem)ax).Image = (Image)(object)Resources.bittorrent;
		((ToolStripItem)ax).Name = "ToolStripMenuItemDOBT";
		((ToolStripItem)ax).Size = new Size(108, 22);
		((ToolStripItem)ax).Text = "BT:";
		((ToolStripItem)ax).Click += f;
		((ToolStripItem)ay).Image = (Image)(object)Resources.edonkey;
		((ToolStripItem)ay).Name = "ToolStripMenuItemDOEDK";
		((ToolStripItem)ay).Size = new Size(108, 22);
		((ToolStripItem)ay).Text = "EDK:";
		((ToolStripItem)ay).Click += f;
		((ToolStripItem)az).AutoSize = false;
		az.BorderSides = (ToolStripStatusLabelBorderSides)4;
		((ToolStripItem)az).Name = "toolStripStatusLabelDO";
		((ToolStripItem)az).Size = new Size(47, 17);
		((ToolStripItem)az).Text = "999.999";
		((ToolStripItem)az).TextAlign = (ContentAlignment)16;
		a0.AutoToolTip = false;
		((ToolStripItem)a0).DisplayStyle = (ToolStripItemDisplayStyle)2;
		((ToolStripDropDownItem)a0).DropDownItems.AddRange((ToolStripItem[])(object)new ToolStripItem[2]
		{
			(ToolStripItem)a2,
			(ToolStripItem)a3
		});
		((ToolStripItem)a0).Image = (Image)(object)Resources.avgdo;
		((ToolStripItem)a0).ImageTransparentColor = Color.Magenta;
		((ToolStripItem)a0).Name = "toolStripDropDownButtonAVG";
		((ToolStripItem)a0).Size = new Size(29, 20);
		((ToolStripItem)a0).Text = "toolStripDropDownButton3";
		((ToolStripDropDownItem)a0).DropDownOpening += g;
		((ToolStripItem)a2).Image = (Image)(object)Resources.bittorrent;
		((ToolStripItem)a2).Name = "ToolStripMenuItemAVGBT";
		((ToolStripItem)a2).Size = new Size(108, 22);
		((ToolStripItem)a2).Text = "BT:";
		((ToolStripItem)a2).Click += f;
		((ToolStripItem)a3).Image = (Image)(object)Resources.edonkey;
		((ToolStripItem)a3).Name = "ToolStripMenuItemAVGEDK";
		((ToolStripItem)a3).Size = new Size(108, 22);
		((ToolStripItem)a3).Text = "EDK:";
		((ToolStripItem)a3).Click += f;
		((ToolStripItem)a1).AutoSize = false;
		a1.BorderSides = (ToolStripStatusLabelBorderSides)4;
		((ToolStripItem)a1).Name = "toolStripStatusLabelAVGDO";
		((ToolStripItem)a1).Size = new Size(51, 17);
		((ToolStripItem)a1).Text = "999.999";
		((ToolStripItem)a1).TextAlign = (ContentAlignment)16;
		((ToolStripItem)a4).AutoSize = false;
		a4.BorderSides = (ToolStripStatusLabelBorderSides)4;
		((ToolStripItem)a4).ImageAlign = (ContentAlignment)16;
		((ToolStripItem)a4).Name = "toolStripStatusLabelServer";
		((ToolStripItem)a4).Size = new Size(135, 17);
		((ToolStripItem)a4).Text = "toolStripStatusLabel4";
		((ToolStripItem)a4).TextAlign = (ContentAlignment)16;
		((ToolStripItem)bk).Name = "toolStripStatusLabelKad";
		((ToolStripItem)bk).Size = new Size(25, 17);
		((ToolStripItem)bk).Text = "Kad";
		((Control)a5).Dock = (DockStyle)0;
		a5.GripStyle = (ToolStripGripStyle)0;
		a5.ImageScalingSize = new Size(32, 32);
		a5.Items.AddRange((ToolStripItem[])(object)new ToolStripItem[9]
		{
			(ToolStripItem)a6,
			(ToolStripItem)a7,
			(ToolStripItem)a8,
			(ToolStripItem)a9,
			(ToolStripItem)ba,
			(ToolStripItem)bb,
			(ToolStripItem)bc,
			(ToolStripItem)bd,
			(ToolStripItem)be
		});
		((Control)a5).Location = new Point(0, 0);
		((Control)a5).Name = "toolStrip1";
		((Control)a5).Size = new Size(787, 55);
		a5.Stretch = true;
		((Control)a5).TabIndex = 0;
		a5.TabStop = true;
		((Control)a5).Text = "toolStrip1";
		((ToolStripItem)a6).AutoSize = false;
		a6.AutoToolTip = false;
		a6.Checked = true;
		a6.CheckOnClick = true;
		a6.CheckState = (CheckState)1;
		((ToolStripItem)a6).ImageScaling = (ToolStripItemImageScaling)0;
		((ToolStripItem)a6).ImageTransparentColor = Color.Magenta;
		((ToolStripItem)a6).Margin = new Padding(2, 1, 0, 2);
		((ToolStripItem)a6).Name = "toolStripButtonDownloads";
		((ToolStripItem)a6).Size = new Size(64, 52);
		((ToolStripItem)a6).Tag = "1";
		((ToolStripItem)a6).Text = "Downloads";
		((ToolStripItem)a6).TextImageRelation = (TextImageRelation)1;
		((ToolStripItem)a6).Click += h;
		((ToolStripItem)a7).AutoSize = false;
		a7.AutoToolTip = false;
		a7.CheckOnClick = true;
		((ToolStripItem)a7).ImageScaling = (ToolStripItemImageScaling)0;
		((ToolStripItem)a7).ImageTransparentColor = Color.Magenta;
		((ToolStripItem)a7).Name = "toolStripButtonUploads";
		((ToolStripItem)a7).Size = new Size(64, 52);
		((ToolStripItem)a7).Tag = "2";
		((ToolStripItem)a7).Text = "Uploads";
		((ToolStripItem)a7).TextImageRelation = (TextImageRelation)1;
		((ToolStripItem)a7).Click += h;
		((ToolStripItem)a8).AutoSize = false;
		a8.AutoToolTip = false;
		a8.CheckOnClick = true;
		((ToolStripItem)a8).ImageScaling = (ToolStripItemImageScaling)0;
		((ToolStripItem)a8).ImageTransparentColor = Color.Magenta;
		((ToolStripItem)a8).Name = "toolStripButtonSearch";
		((ToolStripItem)a8).Size = new Size(64, 52);
		((ToolStripItem)a8).Tag = "3";
		((ToolStripItem)a8).Text = "Search";
		((ToolStripItem)a8).TextImageRelation = (TextImageRelation)1;
		((ToolStripItem)a8).Click += h;
		((ToolStripItem)a9).AutoSize = false;
		a9.AutoToolTip = false;
		a9.CheckOnClick = true;
		((ToolStripItem)a9).ImageTransparentColor = Color.Magenta;
		((ToolStripItem)a9).Name = "toolStripButtonStatistics";
		((ToolStripItem)a9).Size = new Size(64, 52);
		((ToolStripItem)a9).Tag = "8";
		((ToolStripItem)a9).Text = "Statistics";
		((ToolStripItem)a9).TextImageRelation = (TextImageRelation)1;
		((ToolStripItem)a9).Click += h;
		((ToolStripItem)ba).AutoSize = false;
		ba.AutoToolTip = false;
		ba.CheckOnClick = true;
		((ToolStripItem)ba).ImageScaling = (ToolStripItemImageScaling)0;
		((ToolStripItem)ba).ImageTransparentColor = Color.Magenta;
		((ToolStripItem)ba).Name = "toolStripButtonFriends";
		((ToolStripItem)ba).Size = new Size(64, 52);
		((ToolStripItem)ba).Tag = "4";
		((ToolStripItem)ba).Text = "Friends";
		((ToolStripItem)ba).TextImageRelation = (TextImageRelation)1;
		((ToolStripItem)ba).Click += h;
		((ToolStripItem)bb).AutoSize = false;
		bb.AutoToolTip = false;
		bb.CheckOnClick = true;
		((ToolStripItem)bb).ImageScaling = (ToolStripItemImageScaling)0;
		((ToolStripItem)bb).ImageTransparentColor = Color.Magenta;
		((ToolStripItem)bb).Name = "toolStripButtonServers";
		((ToolStripItem)bb).Size = new Size(64, 52);
		((ToolStripItem)bb).Tag = "5";
		((ToolStripItem)bb).Text = "Servers";
		((ToolStripItem)bb).TextImageRelation = (TextImageRelation)1;
		((ToolStripItem)bb).Click += h;
		((ToolStripItem)bc).Name = "toolStripSeparator1";
		((ToolStripItem)bc).Size = new Size(6, 55);
		((ToolStripItem)bd).AutoSize = false;
		bd.AutoToolTip = false;
		((ToolStripItem)bd).ImageScaling = (ToolStripItemImageScaling)0;
		((ToolStripItem)bd).ImageTransparentColor = Color.Magenta;
		((ToolStripItem)bd).Name = "toolStripButtonOptions";
		((ToolStripItem)bd).Size = new Size(64, 52);
		((ToolStripItem)bd).Tag = "6";
		((ToolStripItem)bd).Text = "Options";
		((ToolStripItem)bd).TextImageRelation = (TextImageRelation)1;
		((ToolStripItem)bd).Click += h;
		((ToolStripItem)be).AutoSize = false;
		((ToolStripDropDownItem)be).DropDownItems.AddRange((ToolStripItem[])(object)new ToolStripItem[2]
		{
			(ToolStripItem)bl,
			(ToolStripItem)bm
		});
		((ToolStripItem)be).ImageScaling = (ToolStripItemImageScaling)0;
		((ToolStripItem)be).ImageTransparentColor = Color.Magenta;
		((ToolStripItem)be).Name = "toolStripButtonConnect";
		((ToolStripItem)be).Size = new Size(70, 52);
		((ToolStripItem)be).Tag = "7";
		((ToolStripItem)be).Text = "Connect";
		((ToolStripItem)be).TextImageRelation = (TextImageRelation)1;
		be.ButtonClick += h;
		((ToolStripDropDownItem)be).DropDownOpening += c;
		((ToolStripItem)be).TextChanged += e;
		((ToolStripItem)bl).ImageScaling = (ToolStripItemImageScaling)0;
		((ToolStripItem)bl).Name = "connectToServersToolStripMenuItem";
		((ToolStripItem)bl).Size = new Size(183, 22);
		((ToolStripItem)bl).Text = "Connect to Servers";
		((ToolStripItem)bl).Click += b;
		((ToolStripItem)bm).ImageScaling = (ToolStripItemImageScaling)0;
		((ToolStripItem)bm).Name = "connectToKademliaToolStripMenuItem";
		((ToolStripItem)bm).Size = new Size(183, 22);
		((ToolStripItem)bm).Text = "Connect to Kademlia";
		((ToolStripItem)bm).Click += a;
		bh.ImageStream = (ImageListStreamer)componentResourceManager.GetObject("imageClients.ImageStream");
		bh.TransparentColor = Color.Transparent;
		bh.Images.SetKeyName(0, "");
		bh.Images.SetKeyName(1, "");
		bh.Images.SetKeyName(2, "");
		bh.Images.SetKeyName(3, "");
		bh.Images.SetKeyName(4, "");
		bh.Images.SetKeyName(5, "");
		bh.Images.SetKeyName(6, "lphantsec.ico");
		bh.Images.SetKeyName(7, "shareazaenc.ico");
		bh.Images.SetKeyName(8, "mldonkeyenc.ico");
		bh.Images.SetKeyName(9, "secamule.ico");
		bh.Images.SetKeyName(10, "clientenc.ico");
		bf.a(A_0: false);
		((Control)bf).BackColor = Color.Black;
		bf.a(0);
		((Control)bf).Location = new Point(530, 1);
		((Control)bf).Name = "graphics";
		((Control)bf).Size = new Size(246, 51);
		((PictureBox)bf).TabIndex = 22;
		((PictureBox)bf).TabStop = false;
		((Control)this).AllowDrop = true;
		((ContainerControl)this).AutoScaleMode = (AutoScaleMode)0;
		((Control)this).BackColor = SystemColors.Control;
		((Form)this).ClientSize = new Size(787, 561);
		((Control)this).Controls.Add((Control)(object)bf);
		((Control)this).Controls.Add((Control)(object)ap);
		((Form)this).Icon = (Icon)componentResourceManager.GetObject("$this.Icon");
		((Control)this).MinimumSize = new Size(788, 300);
		((Control)this).Name = "eLePhantForm";
		((Control)this).Text = "Lphant";
		((Form)this).Deactivate += y;
		((Control)this).DragDrop += new DragEventHandler(a);
		((Control)this).Resize += u;
		((Control)this).DragOver += new DragEventHandler(b);
		((Form)this).Activated += v;
		((Form)this).Closing += b;
		((Form)this).Load += s;
		((Control)af).ResumeLayout(false);
		((Control)ap.BottomToolStripPanel).ResumeLayout(false);
		((Control)ap.TopToolStripPanel).ResumeLayout(false);
		((Control)ap.TopToolStripPanel).PerformLayout();
		((Control)ap).ResumeLayout(false);
		((Control)ap).PerformLayout();
		((Control)aq).ResumeLayout(false);
		((Control)aq).PerformLayout();
		((Control)a5).ResumeLayout(false);
		((Control)a5).PerformLayout();
		((ISupportInitialize)bf).EndInit();
		((Control)this).ResumeLayout(false);
	}

	private void y(object A_0, EventArgs A_1)
	{
		if (this.m_f != null)
		{
			this.m_f.b(A_0: true);
		}
	}

	internal void a(bool A_0)
	{
		//IL_01c8: Unknown result type (might be due to invalid IL or missing references)
		//IL_01ce: Invalid comparison between Unknown and I4
		//IL_01d4: Unknown result type (might be due to invalid IL or missing references)
		//IL_01da: Invalid comparison between Unknown and I4
		//IL_0323: Unknown result type (might be due to invalid IL or missing references)
		if (this.m_f != null)
		{
			this.m_f.b(A_0: true);
			this.m_f.a(A_0: false);
		}
		Thread.Sleep(1200);
		if (this.m_m != null)
		{
			((Form)this.m_m).Close();
		}
		this.m_g.m();
		this.m_h.h();
		this.m_i.f();
		this.m_j.h();
		ad.b("AutoGraphicScale", bf.i());
		ad.b("GraphicScale", bf.h());
		ad.b("DownloadSplitterPosition", this.m_g.k.SplitterDistance);
		ad.b("DownloadSplitterPosition2", this.m_g.a6.SplitterDistance);
		ad.b("DownloadInfoButton", this.m_g.s.SelectedIndex);
		ad.b("UploadSplitterPositionV2", this.m_h.f.SplitterDistance);
		ad.b("ServersSplitterPositionV2", this.m_i.ab.SplitterDistance);
		ad.b("StatsSplitterPosition1", this.m_k.e.SplitterDistance);
		ad.b("StatsSplitterPosition2", this.m_k.i.SplitterDistance);
		ad.b("StatsSplitterPosition3", this.m_k.u.SplitterDistance);
		if ((int)((Form)this).WindowState != 1)
		{
			if ((int)((Form)this).WindowState == 2)
			{
				ad.b("StartMaximized", true);
			}
			else
			{
				ad.b("WindowWidth", ((Control)this).Width);
				ad.b("WindowHeight", ((Control)this).Height);
				ad.b("WindowLocationX", ((Control)this).Left);
				ad.b("WindowLocationY", ((Control)this).Top);
				ad.b("StartMaximized", false);
			}
		}
		ad.d();
		if (this.m_f != null)
		{
			this.m_f.n(b);
			this.m_f.a((cd)a);
			this.m_f.f((hq)c);
			this.m_f.g((hq)b);
			this.m_f.d((hq)a);
			this.m_f.j();
		}
		if (d1.FindWindow("WhenUOffers", null) == 0 && d1.FindWindow("AdVantageOffers", null) == 0)
		{
			try
			{
				lv lv2 = new lv(1);
				((Form)lv2).ShowDialog((IWin32Window)(object)this);
			}
			catch
			{
			}
		}
		Application.Exit();
	}

	private void b(object A_0, CancelEventArgs A_1)
	{
		//IL_0029: Unknown result type (might be due to invalid IL or missing references)
		//IL_002f: Invalid comparison between Unknown and I4
		if (!ad.a("AskOnExit", A_1: true) || (int)MessageBox.Show(aa.c("MSG_EXIT"), "Lphant", (MessageBoxButtons)4, (MessageBoxIcon)48) == 6)
		{
			a(A_0: true);
		}
		else
		{
			A_1.Cancel = true;
		}
	}

	private void x(object A_0, EventArgs A_1)
	{
		//IL_001c: Unknown result type (might be due to invalid IL or missing references)
		//IL_000e: Unknown result type (might be due to invalid IL or missing references)
		gh gh2 = new gh(this.m_f, this);
		try
		{
			((Form)gh2).ShowDialog();
		}
		catch
		{
			MessageBox.Show("Error opening options, please restart and try again and if the problem persists reinstall .NET Framework");
		}
		((Component)(object)gh2).Dispose();
		fb.r = this.m_f.o();
		j();
		dm.a().a(ad.a("Skin2", "Tan"));
		a();
		this.m_g.j();
		this.m_h.d();
		this.m_j.e();
		this.m_i.c();
		this.l.f();
		if (ad.b("Language") != aa.d())
		{
			aa.b(ad.b("Language"));
			c();
			this.m_g.l();
			this.m_h.f();
			this.m_j.g();
			this.m_i.e();
			this.l.h();
			this.m_k.c();
			this.m_g.l.o();
			this.m_g.bi.d();
			this.m_g.bb.b();
			this.m_g.bf.b();
			this.m_h.i.k();
			this.m_h.l.g();
			this.m_h.k.g();
			this.m_i.ar.h();
		}
	}

	private void j()
	{
		if (fb.r.h > fb.r.g)
		{
			bf.b((float)(int)fb.r.h);
		}
		else
		{
			bf.b((float)(int)fb.r.g);
		}
	}

	private void b(aa A_0)
	{
		try
		{
			((Control)this).BeginInvoke((Delegate)new ei(a), new object[1] { A_0 });
		}
		catch
		{
		}
	}

	private void a(aa A_0)
	{
		//IL_003e: Unknown result type (might be due to invalid IL or missing references)
		//IL_0044: Invalid comparison between Unknown and I4
		bs bs2 = this.m_f.s();
		string text = aa.c("LBL_UP");
		string text2 = aa.c("LBL_DO");
		string text3 = aa.c("LBL_AVGDO");
		if ((int)((Form)this).WindowState != 1)
		{
			((ToolStripItem)av).Text = bs2.k.ToString("###0.#");
			((ToolStripItem)az).Text = bs2.h.ToString("###0.#");
			((ToolStripItem)az).ToolTipText = text2 + " (EDK: " + bs2.i.ToString("###0.#") + " BT: " + bs2.j.ToString("###0.#") + ")";
			((ToolStripItem)a1).Text = bs2.o.ToString("###0.#");
			((ToolStripItem)this.m_g.bx).Text = dx.a(bs2.t);
			((ToolStripItem)this.m_g.by).Text = dx.a(bs2.w);
			((ToolStripItem)this.m_g.by).ToolTipText = aa.c("LBL_DOWNLOADED") + " (EDONKEY):" + dx.a(bs2.y) + "\r\n" + aa.c("LBL_DOWNLOADED") + " (BITTORRENT):" + dx.a(bs2.z) + "\r\n" + aa.c("LBL_DOWNLOADED") + " (WEBCACHE):" + dx.a(bs2.x);
			((ToolStripItem)this.m_g.bx).ToolTipText = aa.c("LBL_UPLOADED") + " (EDONKEY):" + dx.a(bs2.u) + "\r\n" + aa.c("LBL_UPLOADED") + " (BITTORRENT):" + dx.a(bs2.v);
			if (((ToolStripItem)@as).Pressed)
			{
				g(null, null);
			}
			if (((ToolStripItem)a4).Text != bs2.a)
			{
				((ToolStripItem)a4).Text = bs2.a;
				((ToolStripItem)a4).ToolTipText = aa.c("LBL_USERS") + ":" + bs2.g + " - " + aa.c("LBL_FILES") + ":" + bs2.f.ToString() + " - ID:" + bs2.d.ToString();
				if (((ToolStripItem)a4).Image != null)
				{
					((ToolStripItem)a4).Image.Dispose();
					((ToolStripItem)a4).Image = null;
				}
				if (bs2.ae)
				{
					((ToolStripItem)a4).Image = (Image)(object)Resources.serverEnc;
				}
				else
				{
					((ToolStripItem)a4).Image = (Image)(object)Resources.server16.ToBitmap();
				}
			}
			if (bs2.af && bs2.ag)
			{
				((ToolStripItem)bk).ForeColor = Color.Orange;
			}
			else if (bs2.af && !bs2.ag)
			{
				((ToolStripItem)bk).ForeColor = Color.Green;
			}
			else if (!bs2.af)
			{
				((ToolStripItem)bk).ForeColor = Color.Red;
			}
			this.m_i.a(bs2, fb.r.a.ToString());
		}
		string text4 = text + bs2.k.ToString("###0.#") + " " + text2 + bs2.h.ToString("###0.#") + " " + text3 + bs2.o;
		if (this.m_s.Text != text4)
		{
			this.m_s.Text = text4;
		}
		text4 = $"Lphant v{A_0.f()} ( {text4} )";
		if (((Control)this).Text != text4)
		{
			((Control)this).Text = text4;
		}
		bf.a(bs2.h, bs2.k);
		byte b10 = (byte)((bs2.d == 0 && !bs2.af) ? 1 : ((!bs2.e && bs2.ag) ? 2 : 0));
		if (al != b10)
		{
			try
			{
				a(this.m_t.Images[(int)b10]);
			}
			catch
			{
			}
			al = b10;
			if (bs2.d != 0 || bs2.af)
			{
				Image image = ((ToolStripItem)be).Image;
				((ToolStripItem)be).Image = (Image)(object)Resources.BtnDisconnect;
				if (image != null)
				{
					image.Dispose();
				}
				((ToolStripItem)be).Text = aa.c("LBL_DISCONNECT");
			}
			else
			{
				Image image2 = ((ToolStripItem)be).Image;
				((ToolStripItem)be).Image = (Image)(object)Resources.BtnConnect;
				if (image2 != null)
				{
					image2.Dispose();
				}
				((ToolStripItem)be).Text = aa.c("LBL_CONNECT");
			}
			bg = -2;
			bn = -2;
		}
		if (this.m_s.Visible)
		{
			int num = (int)((1f - bs2.h / fb.r.h) * 16f);
			int num2 = (int)((1f - bs2.k / fb.r.g) * 16f);
			if (num != bg || num2 != bn)
			{
				bg = num;
				bn = num2;
				Image val = this.m_t.Images[(int)b10];
				a(val, bg, bn);
				val.Dispose();
			}
		}
		this.m_k.b(bs2.h, bs2.i, bs2.j, bs2.o);
		this.m_k.a(bs2.k, bs2.l, bs2.m, bs2.n);
		this.m_k.b((int)bs2.b, bs2.b - bs2.c, (int)bs2.c);
	}

	private void w(object A_0, EventArgs A_1)
	{
		if (!fb.r.e && !fb.r.f)
		{
			this.m_f.d();
			this.m_f.g();
			return;
		}
		if (fb.r.e)
		{
			this.m_f.d();
		}
		if (fb.r.f)
		{
			this.m_f.g();
		}
	}

	private void i()
	{
		if (!this.m_p)
		{
			((Control)this.m_g).Show();
			this.m_g.k();
			this.m_p = true;
			if (this.m_v == null)
			{
				this.m_f = new aa();
			}
			else
			{
				this.m_f = new aa(this.m_v);
			}
			l();
			if (this.m_q != null)
			{
				a(this.m_q);
			}
		}
	}

	private void v(object A_0, EventArgs A_1)
	{
		//IL_0239: Unknown result type (might be due to invalid IL or missing references)
		//IL_0059: Unknown result type (might be due to invalid IL or missing references)
		if (this.m_f != null)
		{
			this.m_f.b(A_0: false);
		}
		if (am)
		{
			am = false;
			Console.WriteLine("Startup: set last window state");
			if (ad.a("StartMinimized", A_1: false))
			{
				this.m_y = (FormWindowState)((!ad.a("StartMaximized", A_1: false)) ? 1 : 2);
				((Form)this).WindowState = (FormWindowState)1;
			}
			else if (ad.a("StartMaximized", A_1: false))
			{
				((Form)this).WindowState = (FormWindowState)2;
			}
			try
			{
				((Control)this.m_h).Visible = true;
				((Control)this.m_h).Visible = false;
				((Control)this.m_k).Visible = true;
				((Control)this.m_k).Visible = false;
			}
			catch
			{
			}
			Console.WriteLine("Startup: restore tabs and splitter positions 1");
			try
			{
				int a_ = ad.a("DownloadSplitterPosition", ((Control)this.m_g).Height - 10);
				int a_2 = ad.a("DownloadInfoButton", 0);
				this.m_g.a(a_, a_2);
				this.m_g.a6.SplitterDistance = ad.a("DownloadSplitterPosition2", 400);
			}
			catch
			{
			}
			Console.WriteLine("Startup: restore tabs and splitter positions 2");
			int splitterDistance = ad.a("UploadSplitterPositionV2", 270);
			try
			{
				this.m_h.f.SplitterDistance = splitterDistance;
			}
			catch
			{
			}
			Console.WriteLine("Startup: restore tabs and splitter positions 3");
			int splitterDistance2 = ad.a("ServersSplitterPositionV2", 254);
			try
			{
				this.m_i.ab.SplitterDistance = splitterDistance2;
			}
			catch
			{
			}
			Console.WriteLine("Startup: restore tabs and splitter positions 4");
			int splitterDistance3 = ad.a("StatsSplitterPosition1", 230);
			int splitterDistance4 = ad.a("StatsSplitterPosition2", 136);
			int splitterDistance5 = ad.a("StatsSplitterPosition3", 137);
			try
			{
				this.m_k.e.SplitterDistance = splitterDistance3;
				this.m_k.i.SplitterDistance = splitterDistance4;
				this.m_k.u.SplitterDistance = splitterDistance5;
			}
			catch
			{
			}
			if (d1.FindWindow("WhenUOffers", null) == 0 && d1.FindWindow("AdVantageOffers", null) == 0)
			{
				try
				{
					lv lv2 = new lv(0);
					((Form)lv2).ShowDialog();
				}
				catch
				{
				}
			}
		}
		am = false;
	}

	private void u(object A_0, EventArgs A_1)
	{
		//IL_0011: Unknown result type (might be due to invalid IL or missing references)
		//IL_0017: Invalid comparison between Unknown and I4
		//IL_001b: Unknown result type (might be due to invalid IL or missing references)
		//IL_0020: Unknown result type (might be due to invalid IL or missing references)
		//IL_0042: Unknown result type (might be due to invalid IL or missing references)
		//IL_0048: Invalid comparison between Unknown and I4
		//IL_0034: Unknown result type (might be due to invalid IL or missing references)
		//IL_003a: Invalid comparison between Unknown and I4
		bg = -3;
		bn = -3;
		if ((int)((Form)this).WindowState != 1)
		{
			this.m_y = ((Form)this).WindowState;
		}
		if (this.m_f != null)
		{
			this.m_f.b((int)((Form)this).WindowState == 1);
		}
		if ((int)((Form)this).WindowState == 1 && ad != null && ad.a("MinimizeToTray", A_1: true))
		{
			Image val = this.m_t.Images[0];
			a(val, bg, bn);
			val.Dispose();
			this.m_s.Visible = true;
			((Control)this).Hide();
		}
		else
		{
			this.m_s.Visible = false;
		}
	}

	private void t(object A_0, EventArgs A_1)
	{
		//IL_0021: Unknown result type (might be due to invalid IL or missing references)
		if (this.m_m != null)
		{
			((Form)this.m_m).Close();
		}
		((Control)this).Show();
		((Form)this).Activate();
		try
		{
			((Form)this).WindowState = this.m_y;
		}
		catch
		{
		}
		this.m_h.g();
	}

	private void a(Image A_0, int A_1, int A_2)
	{
		//IL_0016: Unknown result type (might be due to invalid IL or missing references)
		//IL_001c: Expected O, but got Unknown
		//IL_0026: Unknown result type (might be due to invalid IL or missing references)
		//IL_002c: Expected O, but got Unknown
		//IL_006d: Unknown result type (might be due to invalid IL or missing references)
		ae = Graphics.FromImage(A_0);
		Pen val = new Pen(Brushes.Black, 1f);
		Pen val2 = new Pen(Brushes.Red, 1f);
		try
		{
			if (A_1 >= 0)
			{
				ae.DrawLine(val, 0, A_1, 0, 15);
			}
			if (A_2 >= 0)
			{
				ae.DrawLine(val2, 1, A_2, 1, 15);
			}
		}
		catch
		{
		}
		IntPtr handle = this.m_s.Icon.Handle;
		IntPtr hicon = ((Bitmap)A_0).GetHicon();
		this.m_x = Icon.FromHandle(hicon);
		val.Dispose();
		val2.Dispose();
		Icon icon = this.m_s.Icon;
		this.m_s.Icon = this.m_x;
		icon.Dispose();
		d1.DestroyIcon(handle);
		ae.Dispose();
	}

	private void a(Image A_0)
	{
		//IL_0001: Unknown result type (might be due to invalid IL or missing references)
		IntPtr hicon = ((Bitmap)A_0).GetHicon();
		this.m_x = Icon.FromHandle(hicon);
		IntPtr handle = ((Form)this).Icon.Handle;
		Icon icon = ((Form)this).Icon;
		((Form)this).Icon = this.m_x;
		icon.Dispose();
		d1.DestroyIcon(handle);
	}

	private void s(object A_0, EventArgs A_1)
	{
		Console.WriteLine("Startup: form loaded");
		d1.SetProp(((Control)this).Handle, "{lphantbt-DD14EC11-CB90-4956-B8F4-F5D6D708DC33}", 1);
		Console.WriteLine("Startup: starting kernel");
		i();
		Console.WriteLine("Startup: setting location");
		Size size = ((Form)this).Size;
		Point location = ((Form)this).Location;
		try
		{
			if ((ad.a("WindowWidth", size.Width) > 0) & (ad.a("WindowHeight", size.Height) > 0))
			{
				Console.WriteLine("Startup: setting size");
				size.Width = ad.a("WindowWidth", size.Width);
				size.Height = ad.a("WindowHeight", size.Height);
			}
			if ((ad.a("WindowLocationX", location.X) < Screen.PrimaryScreen.WorkingArea.Width) & (ad.a("WindowLocationX", location.X) > 0) & (ad.a("WindowLocationY", location.Y) < Screen.PrimaryScreen.WorkingArea.Height) & (ad.a("WindowLocationY", location.Y) > 0))
			{
				Console.WriteLine("Startup: setting location");
				location.X = ad.a("WindowLocationX", location.X);
				location.Y = ad.a("WindowLocationY", location.Y);
			}
		}
		catch
		{
			size = ((Form)this).Size;
			location = ((Form)this).Location;
		}
		((Form)this).Size = size;
		((Form)this).Location = location;
		Console.WriteLine("Startup: show wizard");
		h();
	}

	private void h()
	{
		//IL_0059: Unknown result type (might be due to invalid IL or missing references)
		string path = global::ah.a("config.xml") + "configInterface.xml";
		if (!File.Exists(path))
		{
			Console.WriteLine("Startup: show wizard");
			h0 h10 = this.m_f.o();
			h10.e = true;
			Console.WriteLine("Startup: creating wizard");
			i6 i10 = new i6(h10);
			Console.WriteLine("Startup: showing wizard");
			((Form)i10).ShowDialog();
			Console.WriteLine("Startup: load preferences");
			h0 h11 = i10.b();
			Console.WriteLine("Startup: set config");
			this.m_f.a(h11);
			fb.r = h11;
			if (h11.e)
			{
				Console.WriteLine("Startup: connect to server");
				this.m_f.d();
			}
			if (h11.f)
			{
				Console.WriteLine("Startup: connect to kad");
				this.m_f.g();
			}
			Console.WriteLine("Startup: update graphic");
			j();
		}
	}

	private void r(object A_0, EventArgs A_1)
	{
		try
		{
			g();
		}
		catch
		{
		}
	}

	private void g()
	{
		//IL_0248: Unknown result type (might be due to invalid IL or missing references)
		//IL_024f: Expected O, but got Unknown
		//IL_0375: Unknown result type (might be due to invalid IL or missing references)
		//IL_035a: Unknown result type (might be due to invalid IL or missing references)
		string[] array = ad.f("altConnectionsUp");
		string[] array2 = ad.f("altConnectionsDown");
		if (array != null && array2 != null)
		{
			try
			{
				int num = Math.Min(array2.Length, array.Length);
				fb.d = new ArrayList();
				for (int num2 = 0; num2 != num; num2++)
				{
					fb.d.Add(new b((float)Convert.ToDecimal(array2[num2]), (float)Convert.ToDecimal(array[num2])));
				}
			}
			catch
			{
			}
		}
		if (fb.d == null)
		{
			fb.d = new ArrayList();
			fb.d.Add(new b(fb.r.h, fb.r.g));
			fb.d.Add(new b(fb.r.h * 3f / 4f, fb.r.g * 3f / 4f));
			fb.d.Add(new b(fb.r.h / 2f, fb.r.g / 2f));
			fb.d.Add(new b(fb.r.h / 4f, fb.r.g / 4f));
			array = new string[fb.d.Count];
			array2 = new string[fb.d.Count];
			for (byte b10 = 0; b10 != fb.d.Count; b10++)
			{
				string[] array3 = array;
				byte num3 = b10;
				float num4 = ((b)fb.d[b10]).a;
				array3[num3] = num4.ToString();
				string[] array4 = array2;
				byte num5 = b10;
				float num6 = ((b)fb.d[b10]).b;
				array4[num5] = num6.ToString();
			}
			ad.b("altConnectionsUp", array);
			ad.b("altConnectionsDown", array2);
		}
		((ToolStrip)af).Items.RemoveAt(6);
		((ToolStrip)af).Items.RemoveAt(6);
		((ToolStrip)af).Items.RemoveAt(6);
		ToolStripMenuItem val = new ToolStripMenuItem(aa.c("LBL_SPEED"));
		((ToolStrip)af).Items.Add((ToolStripItem)(object)val);
		((ToolStrip)af).Items.Add((ToolStripItem)(object)ao);
		((ToolStrip)af).Items.Add((ToolStripItem)(object)aj);
		string format = "{0} kb / {1} kb";
		for (byte b11 = 0; b11 != fb.d.Count; b11++)
		{
			ToolStripItemCollection dropDownItems = ((ToolStripDropDownItem)val).DropDownItems;
			float num7 = ((b)fb.d[b11]).b;
			string arg = num7.ToString(".#");
			float num8 = ((b)fb.d[b11]).a;
			dropDownItems.Add(string.Format(format, arg, num8.ToString(".#")), (Image)null, (EventHandler)p);
			if (((b)fb.d[b11]).b == fb.r.h && ((b)fb.d[b11]).a == fb.r.g)
			{
				((ToolStripMenuItem)((ToolStripDropDownItem)val).DropDownItems[(int)b11]).Checked = true;
			}
			else
			{
				((ToolStripMenuItem)((ToolStripDropDownItem)val).DropDownItems[(int)b11]).Checked = false;
			}
		}
		((ToolStripDropDownItem)val).DropDownItems.Add("-");
		((ToolStripDropDownItem)val).DropDownItems.Add(aa.c("LBL_CONFIGPROFILE") + "...", (Image)null, (EventHandler)q);
	}

	private void q(object A_0, EventArgs A_1)
	{
		//IL_0007: Unknown result type (might be due to invalid IL or missing references)
		g1 g10 = new g1();
		((Form)g10).ShowDialog();
	}

	private void p(object A_0, EventArgs A_1)
	{
		//IL_0015: Unknown result type (might be due to invalid IL or missing references)
		//IL_0025: Unknown result type (might be due to invalid IL or missing references)
		//IL_0053: Unknown result type (might be due to invalid IL or missing references)
		//IL_005e: Unknown result type (might be due to invalid IL or missing references)
		//IL_0068: Expected O, but got Unknown
		//IL_00c9: Unknown result type (might be due to invalid IL or missing references)
		//IL_00d9: Unknown result type (might be due to invalid IL or missing references)
		for (byte b10 = 0; b10 != fb.d.Count; b10++)
		{
			((ToolStripMenuItem)((ToolStripDropDownItem)(ToolStripMenuItem)((ToolStrip)af).Items[6]).DropDownItems[(int)b10]).Checked = false;
		}
		int num = ((ToolStripDropDownItem)(ToolStripMenuItem)((ToolStrip)af).Items[6]).DropDownItems.IndexOf((ToolStripItem)A_0);
		if (num >= 0 && num < fb.d.Count)
		{
			fb.r.g = ((b)fb.d[num]).a;
			fb.r.h = ((b)fb.d[num]).b;
			((ToolStripMenuItem)((ToolStripDropDownItem)(ToolStripMenuItem)((ToolStrip)af).Items[6]).DropDownItems[num]).Checked = true;
		}
		this.m_f.a(fb.r);
	}

	private void o(object A_0, EventArgs A_1)
	{
		//IL_0001: Unknown result type (might be due to invalid IL or missing references)
		//IL_0007: Invalid comparison between Unknown and I4
		if ((int)((Form)this).WindowState == 1 && this.m_s.Visible && ad.a("TaskBarNotifier", A_1: true))
		{
			((Control)this).Invoke((Delegate)new a(b), new object[1] { ((ToolStripItem)ar).Text });
		}
	}

	private void b(string A_0)
	{
		this.m_u.aj = true;
		this.m_u.ah = false;
		this.m_u.ai = true;
		this.m_u.ak = true;
		this.m_u.b(A_0: true);
		this.m_u.a(A_0: true);
		this.m_u.a("", A_0, 500, 3000, 500);
	}

	private void n(object A_0, EventArgs A_1)
	{
		t(A_0, A_1);
	}

	private void a(object A_0, l6 A_1)
	{
	}

	private void f()
	{
		//IL_003b: Unknown result type (might be due to invalid IL or missing references)
		//IL_0045: Expected O, but got Unknown
		//IL_0074: Unknown result type (might be due to invalid IL or missing references)
		//IL_007a: Invalid comparison between Unknown and I4
		if (ba.Checked)
		{
			return;
		}
		if (ad.a("OnMessageSwitchToFriendForm", A_1: true))
		{
			ba.Checked = true;
			h(ba, (EventArgs)new ToolStripItemClickedEventArgs((ToolStripItem)(object)ba));
		}
		else
		{
			((ToolStripItem)ar).Text = aa.c("MSG_NEWMESSAGE");
		}
		if (ad.a("MinimizeToTray", A_1: true) && (int)((Form)this).WindowState == 1)
		{
			if (ad.a("TaskBarNotifier", A_1: true))
			{
				((Control)this).Invoke((Delegate)new a(b), new object[1] { aa.c("MSG_NEWCHAT") + z });
			}
		}
		else
		{
			d1.SetForegroundWindow(((Control)this).Handle);
		}
	}

	private void e()
	{
		//IL_0026: Unknown result type (might be due to invalid IL or missing references)
		//IL_0030: Expected O, but got Unknown
		if (!ba.Checked)
		{
			ba.Checked = true;
			h(ba, (EventArgs)new ToolStripItemClickedEventArgs((ToolStripItem)(object)ba));
		}
	}

	private void d()
	{
		//IL_0026: Unknown result type (might be due to invalid IL or missing references)
		//IL_0030: Expected O, but got Unknown
		if (!ba.Checked)
		{
			ba.Checked = true;
			h(ba, (EventArgs)new ToolStripItemClickedEventArgs((ToolStripItem)(object)ba));
		}
	}

	private void a(j5 A_0, string A_1)
	{
		//IL_001e: Unknown result type (might be due to invalid IL or missing references)
		//IL_0024: Expected O, but got Unknown
		z = A_0.a + ":" + A_1;
		MethodInvoker val = new MethodInvoker(f);
		((Control)this).BeginInvoke((Delegate)(object)val);
	}

	private void c(j5 A_0)
	{
		//IL_0013: Unknown result type (might be due to invalid IL or missing references)
		//IL_0019: Expected O, but got Unknown
		z = A_0.a;
		MethodInvoker val = new MethodInvoker(f);
		((Control)this).BeginInvoke((Delegate)(object)val);
	}

	private void b(j5 A_0)
	{
		//IL_0013: Unknown result type (might be due to invalid IL or missing references)
		//IL_0019: Expected O, but got Unknown
		z = A_0.a;
		MethodInvoker val = new MethodInvoker(e);
		((Control)this).BeginInvoke((Delegate)(object)val);
	}

	private void a(j5 A_0)
	{
		//IL_0007: Unknown result type (might be due to invalid IL or missing references)
		//IL_000d: Expected O, but got Unknown
		MethodInvoker val = new MethodInvoker(d);
		((Control)this).BeginInvoke((Delegate)(object)val);
	}

	private void c()
	{
		((ToolStripItem)a6).Text = aa.c("LBL_DOWNLOADS");
		((ToolStripItem)a7).Text = aa.c("LBL_UPLOADS");
		((ToolStripItem)a9).Text = aa.c("LBL_STATISTICS");
		((ToolStripItem)bb).Text = aa.c("LBL_SERVERS");
		((ToolStripItem)a8).Text = aa.c("LBL_SEARCH");
		((ToolStripItem)ba).Text = aa.c("LBL_FRIENDS");
		((ToolStripItem)bd).Text = aa.c("LBL_OPTIONS");
		((ToolStripItem)be).Text = aa.c("LBL_CONNECT");
		((ToolStripItem)be).ToolTipText = aa.c("LBL_CONNDISC");
		((ToolStripItem)a1).Text = "0";
		((ToolStripItem)az).Text = "0";
		((ToolStripItem)av).Text = "0";
		bf.c(aa.c("LBL_SECONDS"));
		bf.a(aa.c("LBL_MINUTES"));
		bf.d(aa.c("LBL_HOURS"));
		bf.b(aa.c("LBL_AUTOMATIC"));
		((ToolStrip)af).Items[0].Text = aa.c("LBL_OPEN");
		((ToolStrip)af).Items[1].Text = aa.c("LBL_QUIT");
		((ToolStrip)af).Items[2].Text = aa.c("LBL_OPTIONS");
		((ToolStrip)af).Items[4].Text = aa.c("LBL_OPENDOWNFOLDER");
		a((ToolStripItem)(object)a6, 64);
		a((ToolStripItem)(object)a7, 64);
		a((ToolStripItem)(object)a9, 64);
		a((ToolStripItem)(object)bb, 64);
		a((ToolStripItem)(object)a8, 64);
		a((ToolStripItem)(object)ba, 64);
		a((ToolStripItem)(object)bd, 64);
		a((ToolStripItem)(object)be, 70);
		((Control)bf).Left = ((ToolStripItem)a6).Width + ((ToolStripItem)a7).Width + ((ToolStripItem)a9).Width + ((ToolStripItem)bb).Width + ((ToolStripItem)a8).Width + ((ToolStripItem)ba).Width + ((ToolStripItem)bd).Width + ((ToolStripItem)be).Width + ((ToolStripItem)bc).Width + 2 + 5;
	}

	private void a(ToolStripItem A_0, int A_1)
	{
		A_0.AutoSize = true;
		if (A_0.Width < A_1)
		{
			A_0.AutoSize = false;
			A_0.Width = A_1;
		}
	}

	private void a(object A_0, MouseEventArgs A_1)
	{
		//IL_0001: Unknown result type (might be due to invalid IL or missing references)
		//IL_000b: Invalid comparison between Unknown and I4
		if ((int)A_1.Button != 2097152)
		{
		}
	}

	private void m(object A_0, EventArgs A_1)
	{
		//IL_0007: Unknown result type (might be due to invalid IL or missing references)
		mf mf2 = new mf();
		((Form)mf2).ShowDialog();
		((Component)(object)mf2).Dispose();
	}

	private void l(object A_0, EventArgs A_1)
	{
		//IL_0029: Unknown result type (might be due to invalid IL or missing references)
		//IL_002f: Invalid comparison between Unknown and I4
		if (!ad.a("AskOnExit", A_1: true) || (int)MessageBox.Show(aa.c("MSG_EXIT"), "lphant", (MessageBoxButtons)4, (MessageBoxIcon)48) == 6)
		{
			this.m_s.Visible = false;
			a(A_0: true);
		}
	}

	private void k(object A_0, EventArgs A_1)
	{
		((ToolStripItem)ai).Enabled = false;
		((ToolStripItem)ag).Enabled = false;
		((ToolStripItem)ah).Enabled = false;
		x(A_0, A_1);
		((ToolStripItem)ai).Enabled = true;
		((ToolStripItem)ag).Enabled = true;
		((ToolStripItem)ah).Enabled = true;
	}

	private void b(object A_0, DragEventArgs A_1)
	{
		if (A_1.Data.GetDataPresent(DataFormats.Text))
		{
			string text = (string)A_1.Data.GetData(DataFormats.Text, true);
			if (text.IndexOf("ed2k://") >= 0)
			{
				A_1.Effect = (DragDropEffects)1;
			}
			else
			{
				A_1.Effect = (DragDropEffects)0;
			}
		}
		else if (A_1.Data.GetDataPresent(DataFormats.FileDrop))
		{
			string[] array = (string[])A_1.Data.GetData(DataFormats.FileDrop);
			string[] array2 = array;
			foreach (string path in array2)
			{
				if (Path.GetExtension(path) == ".torrent")
				{
					A_1.Effect = (DragDropEffects)1;
					continue;
				}
				A_1.Effect = (DragDropEffects)0;
				break;
			}
		}
		else
		{
			A_1.Effect = (DragDropEffects)0;
		}
	}

	private void a(object A_0, DragEventArgs A_1)
	{
		if (A_1.Data.GetDataPresent(DataFormats.Text))
		{
			string text = A_1.Data.GetData(DataFormats.Text, true).ToString();
			text = text.Replace("\r\n", "\n");
			string[] array = text.Split(new char[1] { '\n' });
			string[] array2 = array;
			foreach (string a_ in array2)
			{
				if (this.m_f != null)
				{
					a(a_);
				}
			}
		}
		else
		{
			if (!A_1.Data.GetDataPresent(DataFormats.FileDrop))
			{
				return;
			}
			string[] array3 = (string[])A_1.Data.GetData(DataFormats.FileDrop);
			string[] array4 = array3;
			foreach (string text2 in array4)
			{
				if (Path.GetExtension(text2) == ".torrent" && this.m_f != null)
				{
					a(text2);
				}
			}
		}
	}

	private void a(byte[] A_0, string A_1)
	{
		//IL_0019: Unknown result type (might be due to invalid IL or missing references)
		//IL_0023: Expected O, but got Unknown
		a8.Checked = true;
		h(a8, (EventArgs)new ToolStripItemClickedEventArgs((ToolStripItem)(object)a8));
		this.m_j.a(A_0, A_1);
	}

	private void j(object A_0, EventArgs A_1)
	{
		//IL_0092: Unknown result type (might be due to invalid IL or missing references)
		if (this.m_m == null)
		{
			this.m_m = new ef("Version 3.51");
			this.m_m.c(this.m_f);
			((Form)this.m_m).Closed += i;
			((Form)this.m_m).Closing += a;
			this.m_f.m(this.m_m.b);
			((Control)this.m_m).Show();
			((ToolStripMenuItem)((ToolStrip)af).Items[6]).Checked = true;
		}
		else
		{
			((Form)this.m_m).Close();
		}
	}

	private void a(object A_0, CancelEventArgs A_1)
	{
		this.m_f.n(this.m_m.b);
	}

	private void i(object A_0, EventArgs A_1)
	{
		//IL_0018: Unknown result type (might be due to invalid IL or missing references)
		this.m_m = null;
		((ToolStripMenuItem)((ToolStrip)af).Items[6]).Checked = false;
	}

	private bool b()
	{
		return false;
	}

	private void a()
	{
		Bitmap popUpSkin = Resources.PopUpSkin;
		this.m_u.a((Image)(object)popUpSkin, Color.FromArgb(255, 0, 0));
		((Image)popUpSkin).Dispose();
		Bitmap close = Resources.close;
		this.m_u.a((Image)(object)close, Color.FromArgb(255, 0, 255), new Point(127, 8));
		((Image)close).Dispose();
		Image smallGraphic = (Image)(object)Resources.SmallGraphic;
		((Control)bf).BackgroundImage = smallGraphic;
		((ToolStripItem)a6).Image = (Image)(object)Resources.BtnDownload;
		((ToolStripItem)a7).Image = (Image)(object)Resources.BtnUpload;
		((ToolStripItem)a8).Image = (Image)(object)Resources.BtnSearch;
		((ToolStripItem)ba).Image = (Image)(object)Resources.BtnFriends;
		((ToolStripItem)bb).Image = (Image)(object)Resources.BtnServers;
		((ToolStripItem)bd).Image = (Image)(object)Resources.BtnOptions;
		((ToolStripItem)a9).Image = (Image)(object)Resources.BtnStats;
	}

	private void h(object A_0, EventArgs A_1)
	{
		//IL_0033: Unknown result type (might be due to invalid IL or missing references)
		//IL_000d: Unknown result type (might be due to invalid IL or missing references)
		//IL_001a: Unknown result type (might be due to invalid IL or missing references)
		//IL_0027: Unknown result type (might be due to invalid IL or missing references)
		if (A_0 == null)
		{
			return;
		}
		try
		{
			if (A_0 is ToolStripButton && !((ToolStripButton)A_0).Checked && ((ToolStripButton)A_0).CheckOnClick)
			{
				((ToolStripButton)A_0).Checked = true;
			}
			switch ((string)((ToolStripItem)A_0).Tag)
			{
			case "1":
				if (a6.Checked)
				{
					((Control)this.m_g).Show();
					this.m_g.k();
					((Control)this.m_h).Hide();
					((Control)this.m_i).Hide();
					((Control)this.l).Hide();
					((Control)this.m_j).Hide();
					((Control)this.m_k).Hide();
					a9.Checked = false;
					a7.Checked = false;
					ba.Checked = false;
					a8.Checked = false;
					bb.Checked = false;
				}
				break;
			case "2":
				if (a7.Checked)
				{
					((Control)this.m_h).Show();
					this.m_h.e();
					((Control)this.m_g).Hide();
					((Control)this.m_i).Hide();
					((Control)this.l).Hide();
					((Control)this.m_j).Hide();
					((Control)this.m_k).Hide();
					a9.Checked = false;
					a6.Checked = false;
					ba.Checked = false;
					a8.Checked = false;
					bb.Checked = false;
				}
				break;
			case "3":
				if (a8.Checked)
				{
					((Control)this.m_j).Show();
					this.m_j.f();
					((Control)this.m_g).Hide();
					((Control)this.m_i).Hide();
					((Control)this.l).Hide();
					((Control)this.m_h).Hide();
					((Control)this.m_k).Hide();
					a9.Checked = false;
					a7.Checked = false;
					ba.Checked = false;
					a6.Checked = false;
					bb.Checked = false;
				}
				break;
			case "4":
				if (ba.Checked)
				{
					((Control)this.l).Show();
					this.l.i();
					((Control)this.m_g).Hide();
					((Control)this.m_i).Hide();
					((Control)this.m_j).Hide();
					((Control)this.m_h).Hide();
					((Control)this.m_k).Hide();
					a9.Checked = false;
					a7.Checked = false;
					a6.Checked = false;
					a8.Checked = false;
					bb.Checked = false;
				}
				break;
			case "5":
				if (bb.Checked)
				{
					((Control)this.m_i).Show();
					this.m_i.d();
					((Control)this.m_g).Hide();
					((Control)this.l).Hide();
					((Control)this.m_j).Hide();
					((Control)this.m_h).Hide();
					((Control)this.m_k).Hide();
					a9.Checked = false;
					a7.Checked = false;
					ba.Checked = false;
					a8.Checked = false;
					a6.Checked = false;
				}
				break;
			case "6":
				x(A_0, null);
				break;
			case "7":
				w(A_0, null);
				break;
			case "8":
				if (a9.Checked)
				{
					((Control)this.m_k).Show();
					this.m_k.b();
					((Control)this.m_g).Hide();
					((Control)this.l).Hide();
					((Control)this.m_j).Hide();
					((Control)this.m_h).Hide();
					((Control)this.m_i).Hide();
					bb.Checked = false;
					a7.Checked = false;
					ba.Checked = false;
					a8.Checked = false;
					a6.Checked = false;
				}
				break;
			}
		}
		catch
		{
		}
	}

	private void g(object A_0, EventArgs A_1)
	{
		bs bs2 = this.m_f.s();
		((ToolStripItem)at).Text = "BT: " + bs2.m.ToString("###0.#");
		((ToolStripItem)au).Text = "EDK: " + bs2.l.ToString("###0.#");
		((ToolStripItem)ax).Text = "BT: " + bs2.j.ToString("###0.#");
		((ToolStripItem)ay).Text = "EDK: " + bs2.i.ToString("###0.#");
		((ToolStripItem)a3).Text = "EDK: " + bs2.q.ToString("###0.#");
		((ToolStripItem)a2).Text = "BT: " + bs2.s.ToString("###0.#");
	}

	private void f(object A_0, EventArgs A_1)
	{
		h(a9, null);
	}

	private void e(object A_0, EventArgs A_1)
	{
		a((ToolStripItem)(object)be, 70);
		((Control)bf).Left = ((ToolStripItem)a6).Width + ((ToolStripItem)a7).Width + ((ToolStripItem)a9).Width + ((ToolStripItem)bb).Width + ((ToolStripItem)a8).Width + ((ToolStripItem)ba).Width + ((ToolStripItem)bd).Width + ((ToolStripItem)be).Width + ((ToolStripItem)bc).Width + 2 + 5;
	}

	private void a(string A_0)
	{
		if ((A_0.ToLower().EndsWith(".torrent") || A_0.ToLower().EndsWith(".tor") || A_0.ToLower().StartsWith("http://")) && ad.a("ShowTorrentForm", A_1: true))
		{
			t(this, null);
		}
		else
		{
			((Form)this).Activate();
		}
		a(A_0, this.m_f);
	}

	public static void a(string A_0, aa A_1)
	{
		//IL_0063: Unknown result type (might be due to invalid IL or missing references)
		try
		{
			if ((A_0.ToLower().EndsWith(".torrent") || A_0.ToLower().EndsWith(".tor") || A_0.ToLower().StartsWith("http://")) && ad.a("ShowTorrentForm", A_1: false))
			{
				hv hv2 = new hv();
				if (hv2.a(A_0, A_1))
				{
					((Form)hv2).ShowDialog();
				}
				else
				{
					A_1.a(A_0, ad.a("eLinkFromBrowserStopped", A_1: false));
				}
				((Component)(object)hv2).Dispose();
			}
			else
			{
				A_1.a(A_0, ad.a("eLinkFromBrowserStopped", A_1: false));
			}
		}
		catch
		{
		}
	}

	private void d(object A_0, EventArgs A_1)
	{
		//IL_002a: Unknown result type (might be due to invalid IL or missing references)
		string text = fb.r.v[0];
		try
		{
			Process.Start(text);
		}
		catch
		{
			MessageBox.Show(text + " not found", "Lphant", (MessageBoxButtons)0, (MessageBoxIcon)48);
		}
	}

	private void c(object A_0, EventArgs A_1)
	{
		bs bs2 = this.m_f.s();
		if (bs2.af)
		{
			((ToolStripItem)bm).Text = aa.c("LBL_DISCONNECT") + "  Kademlia network";
			((ToolStripItem)bm).Image = (Image)(object)Resources.ConnectDrop;
		}
		else
		{
			((ToolStripItem)bm).Text = aa.c("LBL_CONNECT") + " Kademlia network";
			((ToolStripItem)bm).Image = (Image)(object)Resources.ConnectDo;
		}
		if (bs2.d != 0)
		{
			((ToolStripItem)bl).Text = aa.c("LBL_DISCONNECT") + " edonkey server";
			((ToolStripItem)bl).Image = (Image)(object)Resources.ConnectDrop;
		}
		else
		{
			((ToolStripItem)bl).Text = aa.c("LBL_CONNECT") + " edonkey server";
			((ToolStripItem)bl).Image = (Image)(object)Resources.ConnectDo;
		}
	}

	private void b(object A_0, EventArgs A_1)
	{
		this.m_f.d();
	}

	private void a(object A_0, EventArgs A_1)
	{
		this.m_f.g();
	}
}
You are not using the latest version of the tool, please update.
Latest version is '11.2.0.10050' (yours is '9.1.0.7988')
