using System.Collections;
using System.IO;
using System.Xml;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CCategoriesList
{
	public ArrayList List;

	private string m_xmlRootNode;

	private string m_version;

	private string m_currentversion;

	private string m_configDirectory;

	private string m_fileName;

	public string this[uint ID]
	{
		get
		{
			for (int i = 0; i < List.Count; i++)
			{
				CCategory cCategory = (CCategory)List[i];
				if (cCategory.ID == ID)
				{
					return cCategory.Name;
				}
			}
			return "";
		}
	}

	public CCategoriesList()
	{
		m_xmlRootNode = "lphantCategoriest";
		m_version = "0.1";
		m_configDirectory = CKernel.DllDirectory;
		m_fileName = "categories.xml";
		List = new ArrayList();
		m_Load();
	}

	private void m_Load()
	{
		//IL_0000: Unknown result type (might be due to invalid IL or missing references)
		//IL_0006: Expected O, but got Unknown
		try
		{
			XmlDocument val = new XmlDocument();
			val.Load(Path.Combine(m_configDirectory, m_fileName));
			m_currentversion = ((XmlNode)((XmlNode)val.DocumentElement).Attributes["version"]).InnerText;
			m_SetValueFromXmlElement(((XmlNode)val.DocumentElement)["Categories"]);
		}
		catch
		{
		}
	}

	private void m_SetValueFromXmlElement(XmlElement element)
	{
		//IL_0019: Unknown result type (might be due to invalid IL or missing references)
		//IL_001f: Expected O, but got Unknown
		try
		{
			XmlNodeList childNodes = ((XmlNode)element).ChildNodes;
			foreach (XmlElement item in childNodes)
			{
				XmlElement val = item;
				if (!(((XmlNode)val).Name == "Category"))
				{
					continue;
				}
				CCategory cCategory = new CCategory();
				cCategory.Name = ((XmlNode)((XmlNode)val).Attributes["Name"]).InnerText;
				cCategory.AutoString = ((XmlNode)((XmlNode)val).Attributes["AutoString"]).InnerText;
				cCategory.Color = uint.Parse(((XmlNode)((XmlNode)val).Attributes["Color"]).InnerText);
				cCategory.ID = uint.Parse(((XmlNode)((XmlNode)val).Attributes["ID"]).InnerText);
				if (val.HasAttribute("Folder"))
				{
					cCategory.Folder = ((XmlNode)((XmlNode)val).Attributes["Folder"]).InnerText;
					if (!Directory.Exists(cCategory.Folder))
					{
						cCategory.Folder = null;
					}
				}
				List.Add(cCategory);
			}
		}
		catch
		{
			CLog.Log(Constants.Log.Info, "Error loading categories list");
		}
	}

	public bool Save()
	{
		//IL_0008: Unknown result type (might be due to invalid IL or missing references)
		//IL_000e: Expected O, but got Unknown
		lock (this)
		{
			try
			{
				XmlDocument val = new XmlDocument();
				val.LoadXml("<?xml version=\"1.0\"?>\n<" + m_xmlRootNode + " version = \"" + m_version + "\" />");
				((XmlNode)val.DocumentElement).AppendChild((XmlNode)(object)m_ToXmlElement(val));
				val.Save(Path.Combine(m_configDirectory, m_fileName));
			}
			catch
			{
				return false;
			}
			return true;
		}
	}

	private XmlElement m_ToXmlElement(XmlDocument doc)
	{
		XmlElement val = doc.CreateElement("Categories");
		foreach (CCategory item in List)
		{
			XmlElement val2 = doc.CreateElement("Category");
			XmlAttribute val3 = doc.CreateAttribute("Name");
			((XmlNode)val3).InnerText = item.Name;
			((XmlNode)val2).Attributes.Append(val3);
			val3 = doc.CreateAttribute("AutoString");
			((XmlNode)val3).InnerText = item.AutoString;
			((XmlNode)val2).Attributes.Append(val3);
			val3 = doc.CreateAttribute("Color");
			((XmlNode)val3).InnerText = item.Color.ToString();
			((XmlNode)val2).Attributes.Append(val3);
			val3 = doc.CreateAttribute("ID");
			((XmlNode)val3).InnerText = item.ID.ToString();
			((XmlNode)val2).Attributes.Append(val3);
			if (item.Folder != null && item.Folder.Length > 0 && Directory.Exists(item.Folder))
			{
				val3 = doc.CreateAttribute("Folder");
				((XmlNode)val3).InnerText = item.Folder;
				((XmlNode)val2).Attributes.Append(val3);
			}
			((XmlNode)val).AppendChild((XmlNode)(object)val2);
		}
		return val;
	}

	public bool AddorUpdateCategory(uint ID, string name, string auto, uint color, string folder)
	{
		uint num = ID;
		CCategory cCategory = null;
		if (num != 0)
		{
			foreach (CCategory item in List)
			{
				if (item.ID == num)
				{
					cCategory = item;
				}
			}
		}
		else
		{
			uint num2 = 1u;
			foreach (CCategory item2 in List)
			{
				if (item2.ID >= num2)
				{
					num2 = item2.ID + 1;
				}
			}
			num = num2;
		}
		if (cCategory == null)
		{
			cCategory = new CCategory();
			List.Add(cCategory);
		}
		cCategory.ID = num;
		cCategory.Name = name;
		cCategory.Color = color;
		cCategory.AutoString = auto;
		if (Directory.Exists(folder) || folder.Length == 0)
		{
			cCategory.Folder = folder;
		}
		Save();
		return true;
	}

	public bool RemoveCategory(uint ID)
	{
		foreach (CCategory item in List)
		{
			if (item.ID == ID)
			{
				List.Remove(item);
				Save();
				return true;
			}
		}
		return false;
	}

	public CCategory GetCategoryByName(string name)
	{
		foreach (CCategory item in List)
		{
			if (item.Name == name)
			{
				return item;
			}
		}
		return null;
	}

	public CCategory GetCategoryByID(uint id)
	{
		foreach (CCategory item in List)
		{
			if (item.ID == id)
			{
				return item;
			}
		}
		return null;
	}

	public uint GetAutoCategory(string fileName)
	{
		foreach (CCategory item in List)
		{
			if (item.AutoString.Length <= 0)
			{
				continue;
			}
			string[] array = item.AutoString.Split(new char[1] { ' ' });
			string[] array2 = array;
			foreach (string text in array2)
			{
				if (fileName.ToLower().IndexOf(text.ToLower()) >= 0)
				{
					return item.ID;
				}
			}
		}
		return 0u;
	}
}
